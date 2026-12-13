"""Create an offline M8 audio corpus. No Soundpad, device or settings access."""

import hashlib
import io
import math
import re
import stat
import struct
import sys
import tempfile
import wave
from pathlib import Path

RATE = 16_000
COUNT = 1_200
MANIFEST_SIZE = 111_738
MANIFEST = "93e992a077d5a8b25c7ea9d3b3c82f7eba186014272edc14024d07ad21f3930b"


def clip_path(index):
    # Equal leaf names deliberately live in separate directories.
    if index in (2, 3):
        return f"set {index}/duplicate.wav"
    if index == 1:
        return "set 1/café 日本語 🎵.wav"
    return f"bulk/clip-{index:04}.wav"


def make_clip(path, index):
    # Quiet integer triangle waves, with 10 ms fades. Longer initial clips
    # leave room for future isolated pause and seek checks.
    frames = RATE * 8 if index <= 3 else RATE // 4
    frequency = (440, 660, 880)[index - 1] if index <= 3 else 900 + index
    fade = RATE // 100
    data = bytearray()
    for i in range(frames):
        phase = i * frequency % RATE
        sample = (abs(4 * phase - 2 * RATE) - RATE) * 1024 // RATE
        sample = sample * min(i, frames - 1 - i, fade) // fade
        data.extend(sample.to_bytes(2, "little", signed=True))
    with path.open("xb") as output, wave.open(output, "wb") as writer:
        writer.setparams((1, 2, RATE, frames, "NONE", "not compressed"))
        writer.writeframes(data)
    with wave.open(str(path), "rb") as reader:
        if reader.getparams()[:5] != (1, 2, RATE, frames, "NONE"):
            raise ValueError(f"unexpected header for index {index}")
        if reader.readframes(frames) != data:
            raise ValueError(f"PCM mismatch for index {index}")
    return frames, hashlib.sha256(path.read_bytes()).hexdigest()


def check_entry(path, *, directory=False, size=None):
    info = path.lstat()
    if getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise ValueError("reparse point")
    if directory:
        if not stat.S_ISDIR(info.st_mode):
            raise ValueError("expected directory")
    elif not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_size != size:
        raise ValueError("unexpected file identity or size")


def verify(root):
    # Only inspect generated names in an operator-controlled, quiescent directory.
    check_entry(root, directory=True)
    manifest = root / "manifest.tsv"
    check_entry(manifest, size=MANIFEST_SIZE)
    contents = manifest.read_bytes()
    if hashlib.sha256(contents).hexdigest() != MANIFEST:
        raise ValueError("manifest identity")
    lines = contents.decode("utf-8").splitlines()
    if len(lines) != COUNT + 1 or lines[0] != "index\tfile\tframes\tsha256":
        raise ValueError("unexpected manifest schema")
    groups = {"set 1", "set 2", "set 3", "bulk"}
    expected = {group: set() for group in groups}
    for group in groups:
        check_entry(root / group, directory=True)
    for index, line in enumerate(lines[1:], 1):
        relative = clip_path(index)
        frames = RATE * 8 if index <= 3 else RATE // 4
        path = root / relative
        check_entry(path, size=44 + 2 * frames)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if line != f"{index}\t{relative}\t{frames}\t{digest}":
            raise ValueError("entry mismatch")
        expected[path.parent.name].add(path.name)
    for directory, names in [(root, groups | {"manifest.tsv"})] + [
        (root / group, files) for group, files in expected.items()
    ]:
        for item in directory.iterdir():
            if item.name not in names:
                raise ValueError("unowned entry")
            names.remove(item.name)
        if names:
            raise ValueError("incomplete inventory")
    print(f"{root.name} verified={COUNT} manifest_sha256={MANIFEST}")
    return lines


def identify_window(samples, rate=RATE):
    """Classify a 100 ms mono fixture window without any playback or capture."""
    if rate not in (RATE, 48_000) or len(samples) != rate // 10:
        raise ValueError("invalid window")
    energy = sum(x * x for x in samples)
    if energy == 0:
        return "silent"
    # Each reference completes an integer number of cycles. Project onto both
    # phases so a shift in the observation window does not change the answer.
    candidate = "unknown"
    detected = 0
    for name, cycles in (("A", 44), ("B", 66), ("C", 88)):
        step = math.tau * cycles / len(samples)
        sine = sum(x * math.sin(step * i) for i, x in enumerate(samples))
        cosine = sum(x * math.cos(step * i) for i, x in enumerate(samples))
        fraction = 2 * (sine * sine + cosine * cosine) / (len(samples) * energy)
        # The three fundamental frequency bins are orthogonal over 100 ms.
        # A dominant tone can mask a second, quieter reference. Reject a
        # second fundamental at or above 0.1% of total window energy.
        if fraction >= 0.001:
            detected += 1
        if fraction >= 0.95:
            candidate = name
    return candidate if detected == 1 else "unknown"


def identify_stereo(pcm):
    """Check one interleaved 48 kHz PCM16 stereo control, never a device or file."""
    if len(pcm) != 4800 * 4:
        raise ValueError("invalid stereo window")
    samples = struct.unpack("<9600h", pcm)
    if any(x in (-32768, 32767) for x in samples):
        return "unknown"
    # Never downmix. A one-sided contaminant or inverted pair could disappear.
    left, right = samples[::2], samples[1::2]
    name = identify_window(left, 48_000)
    if name != identify_window(right, 48_000):
        return "unknown"
    if name != "silent" and sum(x * y for x, y in zip(left, right)) <= 0:
        return "unknown"
    return name


def verify_stereo(a, b, c, alternate):
    def pair(left, right):
        return b"".join(struct.pack("<hh", x, y) for x, y in zip(left, right, strict=True))

    # Repeat each known sample three times. This is an exact duration control,
    # not a model of the Windows mixer or Soundpad's resampling filter.
    signals = [tuple(x for x in mono for _ in range(3)) for mono in (a, b, c)]
    other_tone = tuple(x for x in alternate for _ in range(3))
    if identify_stereo(pair(other_tone, other_tone)) != "unknown":
        raise ValueError("stereo alternate accepted")
    quiet = (0,) * 4800
    silence = pair(quiet, quiet)
    if identify_stereo(silence) != "silent":
        raise ValueError("stereo silence")
    for label, source in zip("ABC", signals, strict=True):
        if identify_stereo(pair(source, source)) != label:
            raise ValueError("stereo fixture")
        for wrong in (quiet, [-x for x in source], (32767,) + source[1:], (-32768,) + source[1:]):
            for left, right in ((source, wrong), (wrong, source)):
                if identify_stereo(pair(left, right)) != "unknown":
                    raise ValueError("invalid stereo pair accepted")
        for other in signals:
            if source is other:
                continue
            mixed = [x + y // 25 for x, y in zip(source, other)]
            for left, right in ((source, other), (source, mixed), (mixed, source), (mixed, mixed)):
                if identify_stereo(pair(left, right)) != "unknown":
                    raise ValueError("asymmetric contamination missed")
    for invalid in (silence[:-1], silence + b"\0", silence * 2):
        try:
            identify_stereo(invalid)
        except ValueError:
            continue
        raise ValueError("invalid stereo length accepted")


def verify_observer(root):
    # Only open pinned synthetic bytes. Never follow paths supplied by Soundpad.
    lines = verify(root)
    windows = []
    for i, expected in enumerate(("A", "B", "C", "unknown"), 1):
        path = root / clip_path(i)
        with path.open("rb") as source:
            data = source.read(44 + 2 * 128_000 + 1)
        if hashlib.sha256(data).hexdigest() != lines[i].split("\t")[-1]:
            raise ValueError("clip changed")
        with wave.open(io.BytesIO(data), "rb") as reader:
            if reader.getparams()[:3] != (1, 2, 16_000):
                raise ValueError("unexpected PCM format")
            reader.setpos(317)
            samples = struct.unpack("<1600h", reader.readframes(1600))
        windows.append(samples)
        shifted = samples[71:] + samples[:71]
        for signal in (samples, [x // 2 for x in shifted]):
            if identify_window(signal) != expected:
                raise ValueError("wrong fixture identification")

    quiet = (0,) * 1600
    a, b, c, _ = windows
    mixed = [x + y for x, y in zip(b, c)]
    for i, source in enumerate((a, b, c)):
        for j, other in enumerate((a, b, c)):
            if i == j:
                continue
            for divisor in (10, 25):
                contaminated = [x + y // divisor for x, y in zip(source, other)]
                if identify_window(contaminated) != "unknown":
                    raise ValueError("quiet second fixture missed")
    if any(identify_window(signal) != "unknown"
           for signal in (mixed, (1,) + quiet[1:], (100,) * 1600)):
        raise ValueError("ambiguous signal accepted")
    for signal, rate in ((a[:-1], RATE), ((0,) * 4410, 44_100), (a, 48_000)):
        try:
            identify_window(signal, rate)
        except ValueError:
            continue
        raise ValueError("invalid rate or length accepted")

    # Independent speaker and virtual microphone observations are required.
    for speakers, mic, expected in (
        (a, a, ("A", "A")),
        (b, quiet, ("B", "silent")),
        (quiet, c, ("silent", "C")),
        (quiet, quiet, ("silent", "silent")),
    ):
        if (identify_window(speakers), identify_window(mic)) != expected:
            raise ValueError("unexpected synthetic route")
    verify_stereo(*windows)
    print("Offline observer verified A/B/C, alternate, gain, phase, mixed levels, routes and stereo")


def controls(root, create):
    # Identical audio for independent filename probes. Never edit an existing file.
    verify(root)
    folder = root.with_name(root.name + "-controls")
    if create:
        folder.mkdir()
    check_entry(folder, directory=True)
    source = (root / clip_path(1)).read_bytes()
    names = {"café 日本語.wav", "control.wav"}
    for name in sorted(names):
        path = folder / name
        if create:
            with path.open("xb") as output:
                output.write(source)
        check_entry(path, size=len(source))
        if path.read_bytes() != source:
            raise ValueError("control content mismatch")
    for item in folder.iterdir():
        if item.name not in names:
            raise ValueError("unexpected control entry")
        names.remove(item.name)
    if names:
        raise ValueError("missing control")
    print("Control aliases verified against manifest row 1")


def latin_pair(root, create):
    # P03 uses two independently identifiable clips. Only the first path is sent.
    controls(root, False)
    folder = root.with_name(root.name + "-latin")
    if not str(folder).isascii():
        raise ValueError("expected ASCII parent")
    if create:
        folder.mkdir()
    check_entry(folder, directory=True)
    requested = "M8-é.wav"
    alternate = requested.encode("utf-8").decode("cp1252")
    names = {requested: 1, alternate: 4}
    if alternate != "M8-\u00c3\u00a9.wav":
        raise ValueError("unexpected character mapping")
    for name, index in names.items():
        path = folder / name
        source = (root / clip_path(index)).read_bytes()
        if create:
            with path.open("xb") as output:
                output.write(source)
        check_entry(path, size=len(source))
        if path.read_bytes() != source:
            raise ValueError("unexpected P03 audio")
    if sorted(item.name for item in folder.iterdir()) != sorted(names):
        raise ValueError("unexpected P03 inventory")
    print("P03 pair verified against manifest rows 1 and 4")


def main():
    target = Path(__file__).resolve().parents[1] / "target"
    if len(sys.argv) != 1:
        choices = ("--verify", "--verify-observer", "--make-controls", "--verify-controls",
                   "--make-latin-pair", "--verify-latin-pair")
        if (len(sys.argv) != 3 or sys.argv[1] not in choices
                or not re.fullmatch(r"m8-clips-[a-z0-9_]{8}", sys.argv[2])):
            raise ValueError("invalid fixture selection")
        check_entry(target, directory=True)
        if sys.argv[1] == "--verify":
            verify(target / sys.argv[2])
        elif sys.argv[1] == "--verify-observer":
            verify_observer(target / sys.argv[2])
        elif sys.argv[1] in ("--make-latin-pair", "--verify-latin-pair"):
            latin_pair(target / sys.argv[2], sys.argv[1] == "--make-latin-pair")
        else:
            controls(target / sys.argv[2], sys.argv[1] == "--make-controls")
        return
    target.mkdir(exist_ok=True)
    check_entry(target, directory=True)
    root = Path(tempfile.mkdtemp(prefix="m8-clips-", dir=target))
    rows = ["index\tfile\tframes\tsha256\n"]
    hashes = set()
    for index in range(1, COUNT + 1):
        relative = clip_path(index)
        path = root / relative
        path.parent.mkdir(exist_ok=True)
        frames, digest = make_clip(path, index)
        if digest in hashes:
            raise ValueError(f"duplicate signal for index {index}")
        hashes.add(digest)
        rows.append(f"{index}\t{relative}\t{frames}\t{digest}\n")
    manifest = "".join(rows).encode("utf-8")
    with (root / "manifest.tsv").open("xb") as output:
        output.write(manifest)
    verify(root)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, wave.Error) as error:
        sys.exit(f"M8 fixture check failed ({type(error).__name__}). Stop and inspect locally.")
