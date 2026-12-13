"""Create an offline M8 audio corpus. No Soundpad, device or settings access."""

import hashlib
import tempfile
import wave
from pathlib import Path

RATE = 16_000
COUNT = 1_200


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


def main():
    target = Path(__file__).resolve().parents[1] / "target"
    target.mkdir(exist_ok=True)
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
    print(f"{root.name} clips={COUNT} manifest_sha256={hashlib.sha256(manifest).hexdigest()}")


if __name__ == "__main__":
    main()
