# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

HeyKeys plays keyboard switch sounds as the user types: synthesized ("modelled") switches by default, plus recordings of physical keyboards. It is two independent native apps, Windows (C#/WinForms) and macOS (Swift/AppKit), plus Python tooling that builds the recording packs both apps read. There are no third-party dependencies, services, or telemetry, and typing is never logged.

## Commands

Python 3.10+ is needed for every build because `tools/icon.py` generates the app icon.

```powershell
.\windows\build.ps1                    # -> dist/windows/HeyKeys.exe + Recordings/
.\windows\build.ps1 -OutputDirectory X # build elsewhere, e.g. while the dist exe is running and locked
```

```sh
python tools/web.py                                      # http://127.0.0.1:4173; quickest way to hear changes, regenerates edited switches on tab focus
python tools/web.py --export DIR                         # static copy for hosting
bash macos/build.sh                                      # -> dist/macos/HeyKeys.app (universal, macOS only)
python tools/recording_pack.py path/to/capture dist/packs # WAVs + recording.json -> .heykeys; refuses to overwrite
python tools/switch_synth.py [id ...]                    # regenerate library/modelled packs (deterministic, stdlib only)
```

There is no test suite or linter. The build is the check: Windows compiles with `/warnaserror`, and CI (`.github/workflows/build.yml`) builds both platforms. macOS code can't be compiled on Windows, so changes there are only verified by CI or a Mac.

## Build constraints

- Windows uses the `csc.exe` that ships with .NET Framework 4.x, which supports **C# 5 only**: no `$""` interpolation, `?.`, `nameof`, `out var`, expression-bodied members, or auto-property initializers. There is no project file. The script compiles every `windows/*.cs`, and new assembly references go in `build.ps1`.
- macOS compiles every `macos/*.swift` with `swiftc` in Swift 5 mode, targeting macOS 12 on arm64 and x86_64. There is no Xcode project.

## The pack format is implemented four times

`.heykeys` parsing, validation, and clip ordering live in `tools/recording_pack.py` (writer), `windows/Recording.cs`, `macos/Recording.swift`, and `web/engine.js`. Change the format, limits, metadata fields, modes, or allowed licenses in all four, and update "Pack format" in `README.md`.

- Clips have no names in the file, so order is the contract. The Python clip lists must match `ClipIndex` / `clipIndex` in the apps.
- Key categories are integers shared across the platforms: 0 regular, 1 space, 2 enter, 3 backspace, 4 modifier, 5 navigation. They match `KEYS` in the Python tool, and each `Keyboard` maps native key codes to them.
- `mode` selects the layout: absent (36 clips), `typing-demo` (3, press only), `switch-preview` (9), `modelled` (60: standard order, five takes).
- Library discovery silently skips packs that fail validation, so a pack missing from the UI usually means it was rejected. Importing it shows an error (specific on Windows, generic on macOS).

## Runtime structure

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
- Each section has its own module: `keyboard.js` (hero), `switches.js`, `typing.js`, `watch.js` (with the working apps in `apps.js`), `world.js`. `build.js` draws the selected switch, `details.js` is "More about it", and `motion.js` owns scrolling and entrances. `app.js` starts the page. `footer.js` draws the small keyboards, `knob.js` is the metal knob (used by `volume.js` and the docs), and `nav.js` and `bars.js` are shared.
- `web/docs.html` with `docs.js` is the docs page: a macropad with one key per topic, showing one `<article>` at a time. To add a topic, add an article and a key, and raise the `max` of the `#flip` slider.
- Motion is off for `prefers-reduced-motion`. `motion.js` drives scrolling itself, so don't add CSS scroll snap.
- `/api/world` in `tools/web.py` stores only totals and time zones, in `.local/world.json` (`--world PATH` overrides it). A static export has no counter. Never show invented numbers.
- The Windows download is served from `dist/windows/HeyKeys.exe`, so rebuild the app to update it.
- `web/engine.js` ports pack parsing, clip order, key categories, tone, pan, and pitch rules from the Windows app, so it is a fourth reader of the pack format: change it with the others. It has no build step or dependencies.

## Sound library

- `library/modelled/` is generated by `tools/switch_synth.py` from `tools/switches.json`; edit the JSON and regenerate, never the packs. `color` and `blurb` there are used only by the web app. Names must be original, not real products. Output is seeded, so an unchanged model reproduces identical bytes. Per-key pitch and per-press variation are added at playback, for modelled packs only, in `AudioMixer.Play` and `Audio.play`; keep the two in step.
- `library/modelled/` and `library/recordings/` are bundled into both apps: embedded resources on Windows, the app bundle's Resources on macOS. Contributions need capture evidence and a CC0 1.0 or CC BY 4.0 license. MIT packs must carry the full `licenseNotice`.
- `library/retired/` keeps packs that no longer ship in any app.
- `library/targets.csv` is the backlog of switches to record.
- `modelled-butterscotch` is the default switch in both apps.
- A recording describes a switch in a specific keyboard build. Words like "thocky" belong in `soundTags`, not in the switch model, feel, or mechanism fields.
