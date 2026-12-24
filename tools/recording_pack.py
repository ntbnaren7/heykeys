"""Package edited keyboard recordings or modelled switches for native HeyClicks playback."""

import argparse
import datetime
import json
from pathlib import Path
import re
import struct
import wave


KEYS = ("regular", "space", "enter", "backspace", "modifier", "navigation")
EVENTS = ("press", "release")
TAKES = range(1, 4)
SWITCH_PREVIEW_CLIPS = (
    "regular-press-1.wav", "regular-press-2.wav", "regular-press-3.wav",
    "regular-release-1.wav", "regular-release-2.wav", "regular-release-3.wav",
    "space-press-1.wav", "enter-press-1.wav", "backspace-press-1.wav",
)
MODELLED_TAKES = 5
MODELLED_CLIPS = tuple(
    f"{key}-{event}-{take}.wav"
    for event in EVENTS for key in KEYS for take in range(1, MODELLED_TAKES + 1)
)
MAX_FRAMES = 24_000
FIELDS = (
    "id", "switchBrand", "switchModel", "switchFeel", "switchMechanism",
    "board", "mount", "caseMaterial", "plate", "keycaps", "stabilizers", "mods",
    "microphone", "setup", "recordedBy", "recordedOn", "license",
)


def read_manifest(path):
    manifest = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(manifest, dict):
        raise ValueError("recording.json must contain an object")
    for field in FIELDS:
        value = manifest.get(field)
        if not isinstance(value, str) or not value.strip() or len(value.strip()) > 300:
            raise ValueError(f"{field} must contain 1–300 characters")
        manifest[field] = value.strip()
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,79}", manifest["id"]):
        raise ValueError("id must be 1–80 lowercase ASCII letters, digits, or hyphens")
    if manifest["license"] not in ("CC0-1.0", "CC-BY-4.0", "MIT"):
        raise ValueError("license must be CC0-1.0, CC-BY-4.0, or MIT")
    if manifest["recordedOn"] != "Unknown":
        if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", manifest["recordedOn"]):
            raise ValueError("recordedOn must be a date in YYYY-MM-DD format or Unknown")
        datetime.date.fromisoformat(manifest["recordedOn"])
    tags = manifest.get("soundTags", [])
    if not isinstance(tags, list) or len(tags) > 12 or any(
        not isinstance(tag, str) or not tag.strip() or len(tag.strip()) > 40 for tag in tags
    ):
        raise ValueError("soundTags must be a list of up to 12 short labels")
    result = {field: manifest[field] for field in FIELDS}
    result["soundTags"] = [tag.strip() for tag in tags]
    if "mode" in manifest:
        if manifest["mode"] not in ("typing-demo", "switch-preview", "modelled"):
            raise ValueError("mode must be typing-demo, switch-preview, or modelled")
        result["mode"] = manifest["mode"]
    for field in ("source", "edits"):
        value = manifest.get(field)
        if value is None and manifest["license"] == "CC0-1.0":
            continue
        if not isinstance(value, str) or not value.strip() or len(value.strip()) > 1000:
            raise ValueError(f"{field} must contain 1–1000 characters for attribution")
        result[field] = value.strip()
    if manifest["license"] == "MIT":
        notice = manifest.get("licenseNotice")
        if not isinstance(notice, str) or not notice.strip() or len(notice) > 6000:
            raise ValueError("MIT recordings must include their full license and copyright notice")
        result["licenseNotice"] = notice.strip()
    return result


def read_take(path):
    with wave.open(str(path), "rb") as wav:
        if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, 48_000):
            raise ValueError(f"{path.name}: expected 48 kHz mono 16-bit PCM")
        frames = wav.getnframes()
        if not 1 <= frames <= MAX_FRAMES:
            raise ValueError(f"{path.name}: must contain 1–{MAX_FRAMES} frames")
        data = wav.readframes(frames)
        if len(data) != frames * 2 or not any(data):
            raise ValueError(f"{path.name}: audio is truncated or silent")
        return struct.pack("<I", frames) + data


def make_pack(directory):
    manifest = read_manifest(directory / "recording.json")
    metadata = json.dumps(manifest, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    if manifest.get("mode") == "typing-demo":
        names = (f"typing-{take}.wav" for take in TAKES)
    elif manifest.get("mode") == "switch-preview":
        names = SWITCH_PREVIEW_CLIPS
    elif manifest.get("mode") == "modelled":
        names = MODELLED_CLIPS
    else:
        names = (f"{key}-{event}-{take}.wav" for event in EVENTS for key in KEYS for take in TAKES)
    clips = [read_take(directory / name) for name in names]
    # Detect copied takes so every event has independently recorded variations.
    if len(set(clips)) != len(clips):
        raise ValueError("Each event and take needs its own recording")
    return manifest["id"], b"HEYCLK01" + struct.pack("<I", len(metadata)) + metadata + b"".join(clips)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="folder containing recording.json and edited WAVs")
    parser.add_argument("output_directory", type=Path, help="directory for the resulting .heyclicks file")
    args = parser.parse_args()
    try:
        pack_id, data = make_pack(args.directory)
        args.output_directory.mkdir(parents=True, exist_ok=True)
        path = args.output_directory / f"{pack_id}.heyclicks"
        with path.open("xb") as file:
            file.write(data)
    except (OSError, ValueError, TypeError, wave.Error, EOFError) as error:
        parser.exit(1, f"{error}\n")
    print(path)


if __name__ == "__main__":
    main()
