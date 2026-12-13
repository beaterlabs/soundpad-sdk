"""Create an offline M8 audio corpus. No Soundpad, device or settings access."""

import hashlib
import re
import stat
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
        choices = ("--verify", "--make-controls", "--verify-controls",
                   "--make-latin-pair", "--verify-latin-pair")
        if (len(sys.argv) != 3 or sys.argv[1] not in choices
                or not re.fullmatch(r"m8-clips-[a-z0-9_]{8}", sys.argv[2])):
            raise ValueError("invalid fixture selection")
        check_entry(target, directory=True)
        if sys.argv[1] == "--verify":
            verify(target / sys.argv[2])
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
