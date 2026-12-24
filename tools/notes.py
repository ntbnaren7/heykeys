"""Turn BUILD_NOTES.md into the website's build notes page. tools/web.py uses this; run it to check the file.

    python tools/notes.py            list the versions, or say what is wrong with the file

It reads only what BUILD_NOTES.md uses: `## version: title`, a line with when it was released and the systems, paragraphs, pictures
from .github, `### group`, and lists. An item that ends in (Mac) or (Windows) is about that system only.
"""

from html import escape
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent.parent
NOTES = ROOT / "BUILD_NOTES.md"
PICTURES = ROOT / ".github"
SLOT = "<!-- The build notes go here -->"
ICONS = {
    "New": "M12 6v12M6 12h12",
    "Fixed": "m6 12.5 4 4 8-9",
    "Checked": "M9 6h10M9 12h10M9 18h10M5 6h.01M5 12h.01M5 18h.01",
    "Under the keycaps": "M7 13.5 12 16l5-2.5M7 9.5 12 7l5 2.5-5 2.5z",
    "Good to know": "M12 11v6M12 7h.01",
    "On the website": "M5 6h14v12H5zM5 10h14",
    "Files": "M12 5v10m-4-4 4 4 4-4M6 19h12",
}


def inline(text):
    text = escape(text, quote=True)
    text = re.sub(r"`(.+?)`", r"<code>\1</code>", text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    return re.sub(r"\[(.+?)\]\((\S+?)\)", r'<a href="\2">\1</a>', text)


def size(path):
    """The width and height of a .webp picture that has the extended header, as all of ours do."""
    head = path.read_bytes()[:30]
    if head[12:16] != b"VP8X":
        raise SystemExit(f"{path.name}: save it as a .webp with transparency")
    return [int.from_bytes(head[at:at + 3], "little") + 1 for at in (24, 27)]


def item(text, group):
    system = re.search(r" \((Mac|Windows)\)$", text)
    on = tag = ""
    if system:
        text = text[:system.start()]
        on, tag = f' data-on="{system[1].lower()}"', f' <small class="system">{system[1]}</small>'
    figure = re.match(r"\*\*(\d+) (.+?)\*\*(.*)", text)
    if group == "Checked" and figure:
        return f"<li{on}><strong>{figure[1]}</strong> {inline(figure[2] + figure[3])}{tag}</li>"
    # The bold start is a headline of its own, unless the sentence runs on after it.
    headline = re.match(r"\*\*(.+?)\.\*\* (.+)", text)
    if headline:
        return f"<li{on}><h4>{inline(headline[1])}{tag}</h4><p>{inline(headline[2])}</p></li>"
    return f"<li{on}><p>{inline(text)}{tag}</p></li>"


def number(version, older):
    """The version as keycaps. The first part that went up is the one in colour."""
    if not version:
        return '<p class="version" aria-hidden="true">' + "<span></span>" * 3 + "</p>"
    parts = version.split(".")
    before = older.split(".") if older else ["0"] * 3
    raised = next(at for at in range(3) if parts[at] != before[at])
    caps = "<i>.</i>".join(f"<span{' class=raised' if at == raised else ''}>{part}</span>" for at, part in enumerate(parts))
    return f'<p class="version" role="img" aria-label="Version {version}">{caps}</p>'


def read():
    versions = []
    for chunk in re.split(r"^## ", NOTES.read_text(encoding="utf-8"), flags=re.M)[1:]:
        heading, *blocks = [block.strip() for block in re.split(r"\n\s*\n", chunk) if block.strip()]
        name, _, title = heading.partition(": ")
        if not title or not blocks or " · " not in blocks[0]:
            raise SystemExit(f"BUILD_NOTES.md: '{heading}' needs a title after a colon, then a line like '24 December 2026, 9:16 pm IST · Windows and Mac'")
        date, _, systems = blocks[0].partition(" · ")
        number = name if re.fullmatch(r"\d+\.\d+\.\d+", name) else ""
        versions.append({"name": name, "number": number, "title": title, "date": date, "systems": systems, "blocks": blocks[1:]})
    return versions


def article(version, older, latest):
    out, pictures, group = [], [], None
    words = version["systems"]
    systems = " ".join(name.lower() for name in ("Windows", "Mac") if name in words) or "windows mac"

    def close():
        if pictures:
            out.append(f'<div class="pictures">{"".join(pictures)}</div>')
            pictures.clear()

    for block in version["blocks"]:
        if block.startswith("!["):
            for alt, path, caption in re.findall(r'!\[(.*?)\]\((\S+) "(.*?)"\)', block):
                file = PICTURES / Path(path).name
                wide, high = size(file)
                pictures.append(f'<figure><img src="pictures/{file.name}" width="{wide}" height="{high}" loading="lazy" alt="{escape(alt)}"><figcaption>{escape(caption)}</figcaption></figure>')
            continue
        close()
        if block.startswith("### "):
            out.append("</div>" if group else "")
            group = block[4:]
            if group not in ICONS:
                raise SystemExit(f"BUILD_NOTES.md: '{group}' isn't one of {', '.join(ICONS)}")
            icon = f'<svg viewBox="0 0 24 24" aria-hidden="true"><path d="{ICONS[group]}"/></svg>'
            out.append(f'<div class="topic {group.lower().replace(" ", "-")}"><h3><i>{icon}</i>{group}</h3>')
        elif block.startswith("- "):
            out.append("<ul>" + "".join(item(line[2:], group) for line in block.splitlines()) + "</ul>")
        else:
            out.append(f'<p class="{"" if group else "opening"}">{inline(block)}</p>')
    close()
    out.append("</div>" if group else "")
    ident = f'v{version["number"]}' if version["number"] else "before"
    badge = '<b class="latest">Latest</b>' if latest else ""
    long = max(len(word) for word in version["title"].split())
    return (f'<article id="{ident}" class="band" data-name="{version["name"]}" data-number="{version["number"]}" data-systems="{systems}">'
            f'<div class="name" data-in><header>{number(version["number"], older)}{badge}<p class="when"><span>{escape(version["date"])}</span> <span>{escape(words)}</span></p></header>'
            f'<h2 style="--long:{long}">{escape(version["title"])}</h2></div><div class="text" data-in>{"".join(out)}</div></article>')


def page(template):
    versions = read()
    olders = [version["number"] for version in versions[1:]] + [""]
    notes = "\n".join(article(version, older, at == 0) for at, (version, older) in enumerate(zip(versions, olders)))
    if SLOT not in template:
        raise SystemExit(f"web/notes.html has lost its '{SLOT}'")
    return template.replace(SLOT, notes)


if __name__ == "__main__":
    page(SLOT)
    for version in read():
        print(f'{version["name"]:14} {version["title"]} ({version["date"]}, {version["systems"]})')
