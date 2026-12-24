"""Print how often HeyKeys was downloaded, and the website's totals.

    python tools/stats.py            the live website, with the key that `vercel env pull .local/site.env` saves
    python tools/stats.py --local    the copy that tools/web.py runs

The same numbers, and a chart by day, are at https://heykeys.vercel.app/stats, behind the owner's password.

GitHub counts every download of HeyKeys.exe and HeyKeys-macOS.zip: new installs, updates, and the website's buttons. Only
the install line and `heykeys update` also fetch heykeys.ps1 or heykeys.sh, so their count is the command's share. The app itself never reports anything, so the number of people is not known. The downloads of the newest version are the closest thing to it.
"""

import argparse
import json
from pathlib import Path
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parent.parent
RELEASES = "https://api.github.com/repos/ntbnaren7/heykeys/releases?per_page=100"
SITE = {"visits": "Visits", "clicks": "Clicks on links and buttons", "download": "Clicks on Download",
        "install": "Copies of the install line", "github": "Clicks to GitHub"}


def online(settings):
    """Read the live website's totals from its store."""
    lines = (line.split("=", 1) for line in settings.read_text(encoding="utf-8").splitlines() if "=" in line)
    keys = {name: value.strip().strip('"') for name, value in lines}
    totals = []
    for name in ("world", "site"):
        request = Request(f"{keys['KV_REST_API_URL']}/hgetall/{name}", headers={"Authorization": f"Bearer {keys['KV_REST_API_TOKEN']}"})
        with urlopen(request, timeout=20) as answer:
            flat = json.load(answer)["result"]
        totals.append({field: int(count) for field, count in zip(flat[::2], flat[1::2])})
    world, site = totals
    return {"people": world.get("people", 0), "keys": world.get("keys", 0), "site": site}


def row(name, count):
    print(f"  {name:<32}{count:>9,}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--local", action="store_true", help="show what tools/web.py counted on this computer")
    args = parser.parse_args()
    with urlopen(Request(RELEASES, headers={"User-Agent": "stats"}), timeout=20) as answer:
        releases = json.load(answer)
    def count(release, *names):
        return sum(asset["download_count"] for asset in release["assets"] if asset["name"] in names)

    print("\nDownloads of the app")
    for release in releases:
        row(f"{release['tag_name']} for Windows", count(release, "HeyKeys.exe"))
        row(f"{release['tag_name']} for Mac", count(release, "HeyKeys-macOS.zip"))
    total = sum(count(release, "HeyKeys.exe", "HeyKeys-macOS.zip") for release in releases)
    command = min(total, sum(count(release, "heykeys.ps1", "heykeys.sh") for release in releases))
    row("Total", total)
    row("With the install command", command)
    row("Website and GitHub", total - command)
    settings, local = ROOT / ".local/site.env", ROOT / ".local/world.json"
    world = None
    if args.local:
        world = json.loads(local.read_text(encoding="utf-8")) if local.exists() else None
    elif settings.exists():
        world = online(settings)
    else:
        print("\nFor the website's totals, run: vercel env pull .local/site.env")
    if world:
        print("\nWebsite" + (" on this computer" if args.local else ""))
        for name, label in SITE.items():
            row(label, world.get("site", {}).get(name, 0))
        row("People who pressed a key", world["people"])
        row("Keys pressed", world["keys"])
    print()


if __name__ == "__main__":
    main()
