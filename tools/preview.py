"""Build the browser preview of the Mac and Windows apps: the window and the desktop from design/.

    python tools/preview.py              write dist/preview and serve it at http://127.0.0.1:4174
    python tools/preview.py --build      only write dist/preview
"""

import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import shutil

import web


OUT = web.ROOT / "dist" / "preview"
SHARED = ("core.js", "engine.js", "build.js", "keyboard.js", "knob.js", "volume.js")


def build():
    error = web.regenerate()
    if error:
        raise SystemExit(error)
    if OUT.exists():
        shutil.rmtree(OUT)
    shutil.copytree(web.ROOT / "design", OUT)
    page = (OUT / "index.html").read_text(encoding="utf-8")
    window = (OUT / "window.html").read_text(encoding="utf-8")
    (OUT / "index.html").write_text(page.replace("<!-- window.html -->", window), encoding="utf-8", newline="\n")
    shutil.copytree(web.WEB / "fonts", OUT / "fonts")
    for name in SHARED:
        shutil.copy2(web.WEB / name, OUT)
    (OUT / "packs").mkdir()
    packs = web.catalogue(web.LIBRARIES)
    for pack in packs:
        source = web.ROOT / "library" / ("modelled" if pack["group"] == "modelled" else "recordings") / f"{pack['id']}.heykeys"
        # Hosts that check file types refuse .heykeys, so the preview serves the same bytes as .bin.
        pack["url"] = f"packs/{pack['id']}.bin"
        shutil.copy2(source, OUT / pack["url"])
        pack.pop("model", None)
        if pack["group"] == "modelled":
            pack.pop("licenseNotice", None)
    lines = ",\n".join(json.dumps(pack, ensure_ascii=False) for pack in packs)
    (OUT / "packs.json").write_text(f'{{"packs": [\n{lines}\n]}}\n', encoding="utf-8")
    print(OUT)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--port", type=int, default=4174)
    args = parser.parse_args()
    build()
    if args.build:
        return
    ThreadingHTTPServer.request_queue_size = 64  # The default of 5 refuses connections when several files load at once.
    print(f"App preview: http://127.0.0.1:{args.port}", flush=True)
    try:
        ThreadingHTTPServer(("127.0.0.1", args.port), partial(SimpleHTTPRequestHandler, directory=str(OUT))).serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
