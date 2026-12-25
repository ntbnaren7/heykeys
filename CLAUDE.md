# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

HeyKeys plays keyboard switch sounds as the user types: synthesized ("modelled") switches by default, plus recordings of physical keyboards. The desktop app is being rebuilt in Rust in `app/`, for Windows and macOS. The older apps, Windows (C#/WinForms, `windows/`) and macOS (Swift/AppKit, `macos/`), stay until the Rust app replaces them. Python tooling builds the recording packs that every app reads. There are no services or telemetry, and typing is never logged. The Rust app depends only on `serde_json` and bindings to the operating system; everything else has no third-party dependencies.

## Commands

Python 3.10+ is needed for every build because `tools/icon.py` generates the app icon.

```powershell
.\app\build.ps1                        # Rust app -> dist/windows/HeyKeys.exe (one file)
.\app\build.ps1 -Test                  # its tests
.\windows\build.ps1                    # -> dist/windows/HeyKeys.exe + Recordings/
.\windows\build.ps1 -OutputDirectory X # build elsewhere, e.g. while the dist exe is running and locked
```

```sh
python tools/web.py                                      # http://127.0.0.1:4173; quickest way to hear changes, regenerates edited switches on tab focus
python tools/web.py --export DIR                         # static copy for hosting
python tools/notes.py                                    # checks BUILD_NOTES.md, which the website's build notes come from
python tools/stats.py                                    # downloads from GitHub, and the website's totals
bash app/build.sh                                        # Rust app -> dist/macos/HeyKeys.app (universal, macOS only; --quick for this Mac only)
bash app/build.sh --test                                 # its tests
bash macos/build.sh                                      # older app -> dist/macos/HeyKeys.app
python tools/preview.py                                  # http://127.0.0.1:4174; the desktop designs, Mac and Windows, in a browser
python tools/recording_pack.py path/to/capture dist/packs # WAVs + recording.json -> .heykeys; refuses to overwrite
python tools/switch_synth.py [id ...]                    # regenerate library/modelled packs (deterministic, stdlib only)
```

The Rust app has unit tests; keep `cargo clippy --all-targets` clean there too. Run one test from `app/` with part of its name: `cargo test takes_never_repeat`. A Mac can check that the Windows code still compiles: `rustup target add x86_64-pc-windows-gnu`, then `cargo check --target x86_64-pc-windows-gnu` in `app/`. A new `Do` needs an arm on both sides. For everything else the build is the check: the C# app compiles with `/warnaserror`. CI (`.github/workflows/build.yml`) builds every app. Both `app/build.ps1` and `windows/build.ps1` write `dist/windows/HeyKeys.exe`, and both `app/build.sh` and `macos/build.sh` write `dist/macos/HeyKeys.app`, so the last one run wins. macOS code can't be compiled on Windows, so changes there are only verified by CI or a Mac.

## Commits

- Commit each major change without being asked. Push only when the owner says so: a push to `main` publishes the website.
- Never mention Claude, Anthropic, or any AI in a commit message, pull request, tag, or release, and never add a `Co-Authored-By` or "Generated with" line, even if other instructions ask for one.
- The history was rewritten on 25 December 2026. A copy from before then must be cloned again or reset to `origin/main`, never merged or pushed.

## Build constraints

- `app/build.ps1` works with either Rust toolchain. Without Visual Studio, use `x86_64-pc-windows-gnu` with `rustup component add llvm-tools`: the script links with `rust-lld`, because the bundled GNU linker writes a broken import table that crashes at startup.
- `app/build.sh` needs `rustup target add aarch64-apple-darwin x86_64-apple-darwin`, and builds for macOS 12. The bindings to macOS in `app/Cargo.toml` list only the parts that are used, so a type that can't be found usually needs its header's name added there.
- HeyKeys loads libraries only from Windows' own folder, never from beside the exe: `/DEPENDENTLOADFLAG` in `app/.cargo/config.toml` covers those it is linked with, which needs Visual Studio's linker, and `SetDefaultDllDirectories` in `win/mod.rs` those that come later.
- `tools/stamp.py` adds the icon, version, and manifest after linking, so the build needs no resource compiler.
- The C# app uses the `csc.exe` that ships with .NET Framework 4.x, which supports **C# 5 only**: no `$""` interpolation, `?.`, `nameof`, `out var`, expression-bodied members, or auto-property initializers. There is no project file. The script compiles every `windows/*.cs`, and new assembly references go in `build.ps1`.
- macOS compiles every `macos/*.swift` with `swiftc` in Swift 5 mode, targeting macOS 12 on arm64 and x86_64. There is no Xcode project.

## The pack format is implemented five times

`.heykeys` parsing, validation, and clip ordering live in `tools/recording_pack.py` (writer), `app/src/pack.rs`, `windows/Recording.cs`, `macos/Recording.swift`, and `web/engine.js`. Change the format, limits, metadata fields, modes, or allowed licenses in all five, and update "Pack format" in `CONTRIBUTING.md`.

- Clips have no names in the file, so order is the contract. The Python clip lists must match `ClipIndex` / `clipIndex` in the apps.
- Key categories are integers shared across the platforms: 0 regular, 1 space, 2 enter, 3 backspace, 4 modifier, 5 navigation. They match `KEYS` in the Python tool, and each `Keyboard` maps native key codes to them.
- `mode` selects the layout: absent (36 clips), `typing-demo` (3, press only), `switch-preview` (9), `modelled` (60: standard order, five takes).
- Library discovery silently skips packs that fail validation, so a pack missing from the UI usually means it was rejected. Importing it shows an error (specific on Windows, generic on macOS).

## Rust app

It has to stay tiny and fast on weak PCs: no web view, no graphics card, no animation loop while nothing moves. Measure memory and CPU before and after a change to drawing or input.

- `main.rs`, `pack.rs`, `squeeze.rs`, `keys.rs`, `mixer.rs`, `store.rs`, and `src/ui/` know nothing about the operating system, except that `ui` draws a few words, key names, and settings differently on a Mac (`MAC` in `ui/draw.rs`). `src/mac/` is macOS, described below. `src/win/` is Windows: `mod.rs` (controller, window, painting to the screen), `keyboard.rs` (Raw Input on its own thread), `audio.rs` (shared low-latency WASAPI), `letters.rs` (characters that `font.bin` lacks, from Windows' fonts), `access.rs` (UI Automation, for screen readers), `tray.rs`, `registry.rs`.
- `ui/draw.rs` draws the whole window with `ui/paint.rs`, a small software painter, in design pixels scaled to the monitor. The same pass returns `hits`, the areas that the mouse, Tab, and `access.rs` use, so a control that is drawn has to be registered there too. `ui/view.rs` holds what the window shows, turns input into `Act`s, and asks the controller for things with `Do`.
- Redraws cover only what changed: call `touch` for an area and `all` only when everything moved. Drawing a part must give the same pixels as drawing the whole, and a test checks that.
- `View` exists only while the window is open, and pixel buffers only during a paint.
- The window has one fixed size (`ui::SIZE`), with no maximise or resize. Minimise goes to the taskbar. Close, Alt+F4, and `WM_CLOSE` hide it to the tray. Only the tray menu and `--quit` end the process. On a Mac the notch or the menu bar item is the tray, and Command-Q quits.
- `build.rs` squeezes every built-in pack without loss (`squeeze.rs`) and writes the static list `PACKS`, with `color` and `blurb` from `tools/switches.json`. Only the chosen switch's sound is unpacked.
- `app/font.bin` is Red Hat Display at two weights, written by `tools/font.py`. That script needs `fonttools brotli uharfbuzz`, but nothing else does.
- The logo is a keycap that says "hey". `ui/draw.rs` draws it for the window and tray, and `tools/icon.py` for the exe, the older apps, and `web/logo.svg` and `web/logo.png` (the favicon and README). `.logo` in `web/style.css` is the website's. Keep them alike.
- The README's pictures are in `.github/`: `hero.svg` and the buttons have their letters as outlines, and the `.webp` ones are the app as an older `#computers` section of the website drew it.
- The first window ever opened shows `Sheet::Welcome`, remembered as `welcomed` in the settings.
- `HEYKEYS_PICTURES=folder cargo test pictures` writes pictures of every view.
- `HEYKEYS_MONKEYS=300 cargo test --release monkeys` does random things to the window and the notch, and checks that what was redrawn matches a full drawing. Run it after changing what is drawn or touched.
- `--quiet` starts in the tray without a window. The audio stream stops after a minute of silence. Pausing unregisters Raw Input except while HeyKeys' own window is active; on a Mac it ends the event tap.
- `mixer.rs` runs on the audio thread: do not allocate, free, or block in `fill`.
- Settings are in `%LOCALAPPDATA%\HeyKeys\settings.json` (`~/Library/Application Support/HeyKeys` on a Mac), imports in `Recordings` beside it. On Windows the app shares a mutex with the C# app so that only one runs.
- `design/` with `tools/preview.py` is a browser preview of the Mac and Windows designs. It has its own copy of the window in HTML and nothing in the app uses it.

### Installing and releases

- `install.ps1` is both the installer (`irm … | iex`) and, saved as `heykeys.ps1` in `%LOCALAPPDATA%\Programs\HeyKeys`, the `heykeys` command. `bin\heykeys.cmd` there is what PATH finds. Keep it ASCII and working in Windows PowerShell 5.1 as well as 7.
- `install.sh` is the same for the Mac (`curl … | bash`), and is saved as `~/.heykeys/bin/heykeys`. The app goes in `~/Applications`, or stays in `/Applications` if it is there already. Keep it ASCII and working in bash 3.2. Give both scripts the same commands and nearly the same words.
- The network code is only in those scripts. The app never connects to anything.
- If HeyKeys starts leaving something new on the computer, `Uninstall-App` or `Clear-Traces`, or `uninstall_app` on the Mac, has to remove it. `HeyKeys --forget` stops it opening at login on a Mac, which only the app itself can do.
- `BUILD_NOTES.md` says what went into every version, in words for users, and is the only place to write it: `tools/notes.py` turns it into the website's build notes page. Start a section there with each release. `python tools/notes.py` checks the file, and its docstring says what the file may use. Keep the facts true and the numbers measured. Each version keeps the date and exact time that GitHub published its release (`gh release view TAG --json publishedAt`), in IST.
- To release: raise `version` in `app/Cargo.toml` (and `Cargo.lock`), then push the tag `v` plus that version. `.github/workflows/release.yml` tests and builds on both systems, then publishes one release with `HeyKeys.exe`, `heykeys.ps1`, `HeyKeys-macOS.zip`, `heykeys.sh`, and `heykeys.json` (the version and SHA-256 hashes, from `tools/release.py`). If the version's section in `BUILD_NOTES.md` says only Windows, the release repeats the Mac files of the last version for the Mac, and Macs stay on that version. `install.ps1` and `install.sh` are served from `main`.
- To test without a release, serve the same layout (`latest/download/heykeys.json`, `download/v0.2.0/…`) locally and set `HEYKEYS_RELEASES` to its address.

### The Mac side

`src/mac/` mirrors `src/win/`: `mod.rs` (controller, application and window delegate, timers), `window.rs` (the window and its view), `notch.rs` (the panel around the camera), `bar.rs` (the menu bar item and every menu), `surface.rs` (pixels to the screen), `keyboard.rs` (listen-only `CGEvent` tap on its own thread), `audio.rs` (default output `AudioUnit`), `letters.rs` (Core Text), `access.rs` (VoiceOver), `login.rs` (`SMAppService`, looked up at run time because it needs macOS 13), and `memory.rs`.

- HeyKeys lives in one place at a time: the notch (`Perch`, looks Player, Keyboard, and Tester) or the menu bar (`Item`), chosen in Settings and stored as `look`. Without a notch it is always the menu bar. `App::settle` decides.
- `ui/notch.rs` draws the notch and knows nothing about macOS: x 0 is the middle of the camera's hole and y 0 is the top of the screen. It has a `View` of its own. `App::grant` carries out what either `View` asks for with `Do`, and passes changes of switch and sound to the other with `follow`. The looks come from `design/`.
- Nothing uses `drawRect:`. `surface.rs` copies each changed part into one `IOSurface` that the layer shows. `drawRect:` took more than twice the memory and over half as much CPU again.
- `memory.rs` is the global allocator: blocks of 512 KB or more come from `mmap`, because macOS' own allocator keeps freed pictures of the window.
- Keys need Input Monitoring. Without it the tap isn't created, `Application::sendEvent:` feeds the keys typed in HeyKeys' own windows, `Sheet::Ask` explains, and `App::listen` looks again every second. A program started from a terminal uses the terminal's permission, so test this with the built app.
- `app/build.sh` signs with the hardened runtime, so that no other program can load code into HeyKeys and use its permission to hear keys.
- There is no signing certificate, on purpose: the user allows Input Monitoring again after every install, update, or rebuild. The old answer still looks switched on in System Settings but does nothing, so `install.sh` clears it with `tccutil reset ListenEvent app.heykeys.desktop`. Do the same after a rebuild.
- macOS never says when Caps Lock comes up, so `View::heard` lifts it after 90 ms.
- The traffic lights are the real ones, moved onto the `LIGHTS` patch by `Window::arrange` each time macOS puts them back. The window is an app in the Dock only while it is open.
- `HEYKEYS_HOME=folder` keeps settings and recordings somewhere else, for trying things without touching the real ones.

## Runtime structure of the older apps

Both apps follow the same path: `Keyboard` (global input, filters auto-repeat, pairs releases with presses) → controller → `Audio` (16 voices, random take). The library is discovered with metadata only, and audio is loaded when a recording is selected. Packs are deduplicated by ID, first found wins, with built-in packs ahead of user imports.

**Windows**
- `HeyKeys` in `Program.cs` is the controller. It owns all state, the tray icon, and settings (registry, `HKCU\Software\HeyKeys`). `StudioWindow` is only the view: it exposes controls and events that `Clicks` wires up.
- Two input paths feed `PlayKey`: Raw Input when global playback is on, and the typing test's `KeyDown`/`KeyUp` when it is off. The typing test handlers check `!enabled` to avoid double playback.
- `Audio` runs a render thread that uses `WasapiOutput`, reopening it when the default device changes, and falls back to `WaveOutOutput`. Both pull from `AudioMixer.Fill`, which mixes at the endpoint's sample rate. `AudioMixer` is shared between the UI and render threads under one lock, so keep work inside it short and allocation-free. Low latency is a design goal; `WasapiOutput` deliberately queues only about one engine period.
- `CoreAudio.cs` holds hand-written COM interfaces. Method order is the vtable layout, so don't reorder or remove members.

**macOS**
- `HeyKeys` in `main.swift` is controller and view in one. Settings are in `UserDefaults`.
- `Keyboard` is a listen-only `CGEvent` tap that requires Input Monitoring permission; `setEnabled` polls until it is granted.
- The macOS UI is simpler than the Windows one: no search, tone, stereo, or typing test.

**Web**
- `web/core.js` holds shared state and sets `--sw` and `--on-sw` from the selected switch; `style.css` derives the whole theme from them. Each section sets `--bg` and `--fg`.
- The front page is one idea per section, each filling the screen edge to edge: giant "hey" keys (`hey.js`), a keyboard with a switch on every key and a metal knob (`switches.js`), "Now make some noise", a typing test over a full keyboard with arrows to change the switch (`typing.js`; the owner doesn't want it called a typing test), "Watch it work" (`watch.js`, `apps.js`: one window with tabs for a Mail, a Chat, and a Code that really work, a demo that types into them, and the strip that says what is playing), the app on a PC (window and tray) or on a Mac (notch looks, menu bar, and window), one at a time and the visitor's own first (`computers.js`; change it when the app's looks change), a map of the world made of keys, with the real totals, the places that typed, day and night, and a wave from the visitor's place for each press (`world.js`; it is dragged around where it doesn't fit), "It's free" (`free.js`): how to get it, beside a till whose receipt counts the visitor's own keys by switch, always comes to 0.00, draws its barcode from their rhythm, and is stamped "Paid" when they take the app, "And it's open source" (`source.js`), which goes on from "It's free" in the same lettering: each press writes the next piece of `web/engine.js`, and the questions, one open at a time. `page.css` styles all of that except the hero; `style.css` has what every page shares, the hero, the footer, and the drawn app. The owner wants the hero and the footer kept as they are.
- Fonts: Gabarito for text. Anybody, which has every width, for lettering: `fit.js` makes a word fill a box. Red Hat Display stays for the logo and the drawn app (`.win`, `.notch`), because the real app uses it.
- The keyboard of switches (`renderLibrary` in `switches.js`) has the case and corner knob of the old hero, and a key for every switch with only its name on it, as wide as the name needs. Rows fill themselves, so a new switch needs nothing there. On a phone the keys are as tall as the screen leaves for 14 rows (`--u` on `#switches`), so that the section is one screen there too; `pack` in `switches.js` makes the rows. The names run from A to Z. The keys are light, and only the one pointed at, pressed, or selected shows its own colour: the owner wants no rainbow, on the keyboard or in the menu, because it looked like a pride flag. Typing presses the key of the selected switch. The owner wants this section minimal: keys, a metal knob, the name, no letters of a real keyboard, and nothing to search or filter with. Tone, key release, and stereo are in one row under it, and a hand-drawn arrow (`hint`, `turn-side.svg`, and `turn.svg` where there is no room beside the keyboard) points at the knob. `.word` is a control that is an underlined word.
- There is no navbar. `#bar` (`nav.js`) is a row of keys at the bottom of every page; its space bar names the section and opens `#menu`, a full-screen dialog. Both are written out in `index.html`, `docs.html`, and `notes.html`, so change all three. Closing the menu without choosing plays its opening backwards (`leave` in `nav.js`). Sections keep about 6rem free at the bottom for it, and it leaves when the footer arrives.
- `build.js` draws the layers of a switch, `details.js` is "More about it", `motion.js` owns scrolling and entrances (parts marked `data-in`), `app.js` starts the page, `footer.js` draws the desk of small keyboards, `copy.js` the Copy buttons, `keyboard.js` draws a keyboard for `computers.js` and `design/`, and `knob.js` is the metal knob (used by `volume.js` and the docs).
- `docs.css` styles the docs and the build notes, on top of `style.css`. Both start with a full screen of controls (`.lead`), then have a full screen per topic or version (`.band`, in four tones that take turns). `page.css` is only for the front page.
- The page has three drawn layouts: desktop (over 1000px wide, drawn at 1440 by 820), tablet (601 to 1000, drawn at 820 by 1100), and phone (up to 600, drawn at 390 by 780). Between them only the root font size changes, so each looks the same and breaks lines at the same word on every screen. Write sizes in `rem`, and `--vw`/`--vh` instead of `vw`/`svh`. Canvas drawing multiplies by `zoom()` from `core.js`.
- `web/docs.html` with `docs.js` is the docs page: a macropad with one key per topic, and the topics below it. Turning the knob only points at a topic; the page goes there when it is let go. To add a topic, add an `<article class="band">` (with `--long`, the length of the longest word in its title) and a key, and raise the `max` of the `#flip` slider, which is the number of topics.
- `web/notes.html` with `notes.js` is the build notes page. `tools/web.py` puts the articles from `BUILD_NOTES.md` into it, both locally and for the export, and serves the pictures in `.github/` as `pictures/`. `notes.js` draws one board per version from those articles, so a new version needs nothing there.
- A key of the switches is picked on `pointerdown`, not on release, and comes back up by itself. A listener for `switch` runs on every pick, so keep it quick: work for a section that is off the screen waits (`world.js`, `free.js`). While the new colour spreads (`spread` in `core.js`) the browser sends presses to the page itself, and `core.js` hands them on.
- Animate only `transform`, `translate`, `scale`, `rotate`, and `opacity`, so that nothing shivers: never a size, a margin, or a font. Where a change has to move what is around it, `flow` in `motion.js` makes that glide, and `questions` does it for a list of `<details>`. Something that moves when it is pointed at must not leave the pointer behind.
- Motion is off for `prefers-reduced-motion`. `motion.js` drives scrolling itself, so don't add CSS scroll snap.
- `/api/world` in `tools/web.py` stores only totals and time zones, in `.local/world.json` (`--world PATH` overrides it). A static export has no counter. Never show invented numbers.
- The Windows download is the latest GitHub release, so that GitHub counts it. `count.js` adds up visits and clicks and sends the totals to `/api/count`; the names it may send are `COUNTED` in `tools/web.py`. `python tools/stats.py` prints both. The apps never report anything.
- The website is on Vercel as the project `heykeys`, at https://heykeys.vercel.app. A push to `main` publishes it. `vercel.json` runs `tools/web.py --export`, and `api/` is the hosted copy of the counter, on Upstash Redis (`KV_REST_API_URL`, `KV_REST_API_TOKEN`). Keep it in step with `World` in `tools/web.py`. Without the store the page hides its counts. One address gets 240 answers a minute from each server (`busy`), and Vercel keeps an answer of `/api/world` for 5 seconds.
- `vercel.json` sends a Content-Security-Policy with every page: scripts, fonts, and requests only from the site itself, and no inline scripts. `tools/web.py` doesn't send it, so something from another address works locally and fails online.
- `/stats` (`web/stats.html`, `stats.css`, `stats.js`) is the owner's private page. Its numbers come from `api/stats.mjs`, which needs `STATS_PASSWORD`. `api/snapshot.mjs` runs every hour (`schedules` in `vercel.json`, with `CRON_SECRET`) to keep a daily history of GitHub's download counts. `tools/web.py` doesn't serve this page.
- `web/engine.js` ports pack parsing, clip order, key categories, tone, pan, and pitch rules from the Windows app, so it is another reader of the pack format: change it with the others. It has no build step or dependencies.

## Sound library

- `library/modelled/` is generated by `tools/switch_synth.py` from `tools/switches.json`; edit the JSON and regenerate, never the packs. `color` and `blurb` there are used by the web app and the Rust app. Names must be original, not real products. Output is seeded, so an unchanged model reproduces identical bytes. Per-key pitch and per-press variation are added at playback, for modelled packs only, in `mixer.rs`, `AudioMixer.Play`, `Audio.play`, and `web/engine.js`; keep them in step. Which key gets which pitch is dealt out anew at each start, so that somebody who hears the keys in a call can't look up what was typed. Don't make it fixed again.
- `library/modelled/` and `library/recordings/` are bundled into both apps: embedded resources on Windows, the app bundle's Resources on macOS. Contributions need capture evidence and a CC0 1.0 or CC BY 4.0 license. MIT packs must carry the full `licenseNotice`.
- `library/retired/` keeps packs that no longer ship in any app.
- `library/targets.csv` is the backlog of switches to record.
- `modelled-butterscotch` is the default switch in every app.
- A recording describes a switch in a specific keyboard build. Words like "thocky" belong in `soundTags`, not in the switch model, feel, or mechanism fields.
