"""Collect what a release holds in dist/release, from what app/build.ps1 and app/build.sh made.

    python tools/release.py            HeyKeys.exe, HeyKeys-macOS.zip, the heykeys command for each (copies of install.ps1
                                       and install.sh), and heykeys.json
    python tools/release.py v0.2.0     the same, and fails unless the version in app/Cargo.toml is 0.2.0

If BUILD_NOTES.md says that the version is only for Windows, the release repeats the Mac files of the last version for the Mac.
"""

import hashlib
import io
import json
from pathlib import Path
import plistlib
import re
import sys
import urllib.request
import zipfile

import notes

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dist/release"
RELEASES = "https://github.com/ntbnaren7/heykeys/releases/download"
MAC = "HeyKeys-macOS.zip", "heykeys.sh"


def released(version):
    """The Mac files of an earlier release, checked against its own list."""
    def get(name):
        with urllib.request.urlopen(f"{RELEASES}/v{version}/{name}", timeout=60) as answer:
            return answer.read()
    hashes, files = json.loads(get("heykeys.json"))["sha256"], {name: get(name) for name in MAC}
    for name, data in files.items():
        if hashlib.sha256(data).hexdigest() != hashes[name]:
            raise SystemExit(f"{name} of {version} arrived damaged.")
    return files


def main():
    version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "app/Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    if len(sys.argv) > 1 and sys.argv[1] != f"v{version}":
        raise SystemExit(f"The tag is {sys.argv[1]}, but app/Cargo.toml says {version}.")
    noted = notes.read()
    if noted[0]["number"] != version:
        raise SystemExit(f"BUILD_NOTES.md has nothing about {version} yet.")
    mac_version = next(entry["number"] for entry in noted if "Mac" in entry["systems"])
    files = {"HeyKeys.exe": (ROOT / "dist/windows/HeyKeys.exe").read_bytes(), "heykeys.ps1": (ROOT / "install.ps1").read_bytes()}
    if mac_version == version:
        files |= {"HeyKeys-macOS.zip": (ROOT / "dist/macos/HeyKeys-macOS.zip").read_bytes(), "heykeys.sh": (ROOT / "install.sh").read_bytes()}
    else:
        files |= released(mac_version)
    if version.encode("utf-16-le") not in files["HeyKeys.exe"]:
        raise SystemExit(f"dist/windows/HeyKeys.exe is not version {version}. Run app/build.ps1 first.")
    with zipfile.ZipFile(io.BytesIO(files["HeyKeys-macOS.zip"])) as mac:
        if plistlib.loads(mac.read("HeyKeys.app/Contents/Info.plist"))["CFBundleShortVersionString"] != mac_version:
            raise SystemExit(f"HeyKeys-macOS.zip is not version {mac_version}. Run app/build.sh first.")
    OUT.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (OUT / name).write_bytes(data)
    # install.sh takes the last "version" on a line, so all of this has to stay on one line, with the Mac's at the end.
    facts = {"version": version, "sha256": {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}, "mac": {"version": mac_version}}
    (OUT / "heykeys.json").write_text(json.dumps(facts) + "\n", encoding="utf-8", newline="\n")
    print(OUT)


if __name__ == "__main__":
    main()
