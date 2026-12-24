"""Print how often HeyKeys was downloaded, and the website's totals.

    python tools/stats.py [--world PATH]

GitHub counts every download of HeyKeys.exe: new installs, updates, and the website's button. The app itself never reports
anything, so the number of people is not known. The downloads of the newest version are the closest thing to it.
"""

import argparse
import json
from pathlib import Path
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parent.parent
RELEASES = "https://api.github.com/repos/ntbnaren7/heykeys/releases?per_page=100"
SITE = {"visits": "Visits", "clicks": "Clicks on links and buttons", "download": "Clicks on Download for Windows",
        "install": "Copies of the install line", "github": "Clicks to GitHub"}


def row(name, count):
    print(f"  {name:<32}{count:>9,}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--world", type=Path, default=ROOT / ".local/world.json", help="where tools/web.py keeps its counts")
    args = parser.parse_args()
    with urlopen(Request(RELEASES, headers={"User-Agent": "stats"}), timeout=20) as answer:
        releases = json.load(answer)
    print("\nDownloads of HeyKeys.exe")
    counts = [(release["tag_name"], asset["download_count"]) for release in releases for asset in release["assets"] if asset["name"] == "HeyKeys.exe"]
    for version, count in counts:
        row(version, count)
    row("Total", sum(count for _, count in counts))
    if args.world.exists():
        world = json.loads(args.world.read_text(encoding="utf-8"))
        print("\nWebsite")
        for name, label in SITE.items():
            row(label, world.get("site", {}).get(name, 0))
        row("People who pressed a key", world["people"])
        row("Keys pressed", world["keys"])
    print()


if __name__ == "__main__":
    main()
