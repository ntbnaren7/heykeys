"""Collect what a release holds in dist/release, from what app/build.ps1 and app/build.sh made.

    python tools/release.py            HeyKeys.exe, HeyKeys-macOS.zip, the heykeys command for each (copies of install.ps1
                                       and install.sh), and heykeys.json
    python tools/release.py v0.2.0     the same, and fails unless the version in app/Cargo.toml is 0.2.0
"""

import hashlib
import json
from pathlib import Path
import plistlib
import re
import sys
import zipfile

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dist/release"


def main():
    version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "app/Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    if len(sys.argv) > 1 and sys.argv[1] != f"v{version}":
        raise SystemExit(f"The tag is {sys.argv[1]}, but app/Cargo.toml says {version}.")
    files = {"HeyKeys.exe": (ROOT / "dist/windows/HeyKeys.exe").read_bytes(), "heykeys.ps1": (ROOT / "install.ps1").read_bytes(),
             "HeyKeys-macOS.zip": (ROOT / "dist/macos/HeyKeys-macOS.zip").read_bytes(), "heykeys.sh": (ROOT / "install.sh").read_bytes()}
    if version.encode("utf-16-le") not in files["HeyKeys.exe"]:
        raise SystemExit(f"dist/windows/HeyKeys.exe is not version {version}. Run app/build.ps1 first.")
    with zipfile.ZipFile(ROOT / "dist/macos/HeyKeys-macOS.zip") as mac:
        if plistlib.loads(mac.read("HeyKeys.app/Contents/Info.plist"))["CFBundleShortVersionString"] != version:
            raise SystemExit(f"dist/macos/HeyKeys-macOS.zip is not version {version}. Run app/build.sh first.")
    OUT.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (OUT / name).write_bytes(data)
    facts = {"version": version, "sha256": {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}}
    (OUT / "heykeys.json").write_text(json.dumps(facts, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(OUT)


if __name__ == "__main__":
    main()
