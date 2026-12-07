"""Create disposable Soundpad test media without opening Soundpad."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import secrets
import struct
import wave

SAMPLE_RATE = 22050
CLIPS = (
    ("01-anchor.wav", 330, 4),
    ("02-middle.wav", 440, 5),
    ("03-final.wav", 550, 6),
    ("04-insert café 日本語 😀.wav", 660, 3),
)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def tone(frequency, frames):
    # Quiet mono audio with a short taper at each end.
    return b"".join(struct.pack("<h", round(900 * min(1, i / 128, (frames - 1 - i) / 128)
                                             * math.sin(2 * math.pi * frequency * i / SAMPLE_RATE)))
                    for i in range(frames))


def write_clip(path, samples):
    with path.open("xb") as stream, wave.open(stream, "wb") as wav:
        wav.setparams((1, 2, SAMPLE_RATE, 0, "NONE", "not compressed"))
        wav.writeframes(samples)


def prepare(parent, large=False):
    parent = parent.resolve(strict=True)
    if not parent.is_dir():
        raise ValueError("fixture parent must be an existing directory")
    fixture_id = secrets.token_hex(8)
    root = parent / f"m8-fixture-{fixture_id}"
    root.mkdir()
    files = {}
    for name, frequency, seconds in CLIPS:
        path = root / name
        write_clip(path, tone(frequency, SAMPLE_RATE * seconds))
        files[name] = {"sha256": digest(path), "milliseconds": seconds * 1000}
    if large:
        samples = tone(330, SAMPLE_RATE // 20)
        for i in range(1, 1201):
            path = root / f"large-{i:04}.wav"
            write_clip(path, samples)
            files[path.name] = {"sha256": digest(path), "milliseconds": 50}
    with (root / "fixture.json").open("x", encoding="utf-8") as stream:
        json.dump({"schema": 1, "id": fixture_id, "large": large, "files": files}, stream, indent=2)
        stream.write("\n")
    return root


def verify(root):
    root = root.resolve(strict=True)
    manifest = root / "fixture.json"
    if manifest.is_symlink() or manifest.stat().st_size > 256 * 1024:
        raise ValueError("invalid fixture manifest")
    record = json.loads(manifest.read_text(encoding="utf-8"))
    fixture_id = record["id"]
    if record["schema"] != 1 or len(fixture_id) != 16 or any(ch not in "0123456789abcdef" for ch in fixture_id):
        raise ValueError("invalid fixture identity")
    if root.name != f"m8-fixture-{fixture_id}":
        raise ValueError("fixture name does not match its manifest")
    names = {clip[0] for clip in CLIPS}
    if record["large"] is True:
        names.update(f"large-{i:04}.wav" for i in range(1, 1201))
    if set(record["files"]) != names:
        raise ValueError("fixture includes unexpected media")
    for name, info in record["files"].items():
        path = root / name
        if path.is_symlink() or path.resolve(strict=True) != path or digest(path) != info["sha256"]:
            raise ValueError("fixture media does not match its original digest")
    return fixture_id, digest(manifest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parent", type=Path)
    parser.add_argument("--large", action="store_true")
    args = parser.parse_args()
    print(prepare(args.parent, args.large))
