# Contributing to HeyKeys

Thanks for helping. You can [report a problem or suggest something](https://github.com/ntbnaren7/heykeys/issues), [design a switch](#design-a-switch), [record your keyboard](#record-your-keyboard), or [change the code](#build-it).

## Send a change

1. Fork the repository and make a branch.
2. Make one change, and match the style of the code around it.
3. Build what you touched. For the Rust app, also run its tests (`.\app\build.ps1 -Test`, or `bash app/build.sh --test` on a Mac) and `cargo clippy --all-targets`.
4. Open a pull request that says what changed and why. Add a picture if it changes how something looks.

GitHub builds every app for each pull request, so you don't need a Mac to change Windows code, or the other way around.

HeyKeys stays small, quick on old computers, and private. The apps never connect to the internet and never store what is typed. Please talk about a new dependency in an issue first.

## Build it

Everything needs [Python 3.10 or later](https://www.python.org/downloads/), which draws the icon and makes the sound packs.

| Folder | What it is |
| --- | --- |
| `app/` | The app for Windows and macOS, in Rust |
| `macos/` | The previous Mac app, in Swift |
| `windows/` | The previous Windows app, in C# |
| `web/` | The website, in plain JavaScript |
| `library/` | The sound packs |
| `tools/` | Python scripts that make the sounds, icons, and releases |

### Windows

Install [Rust](https://rustup.rs). It needs the Visual Studio C++ build tools, or its GNU toolchain with `rustup component add llvm-tools`.

```powershell
.\app\build.ps1
```

This writes `dist/windows/HeyKeys.exe`, one file that works offline.

### macOS

Install [Rust](https://rustup.rs) and the Xcode Command Line Tools. The app runs on macOS 12 or later, on Apple silicon and Intel.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash app/build.sh
open "dist/macos/HeyKeys.app"
```

`bash app/build.sh --quick` builds only for your own Mac.

HeyKeys asks for **Input Monitoring** the first time, so that it can hear keys in other apps. The build has an ad hoc signature, so macOS asks again after each one that changed something. If HeyKeys is already on in the list but hears nothing, remove it there and add it again. To keep the permission, set `HEYKEYS_SIGN` to the name of your own signing certificate.

### Website

```sh
python tools/web.py
```

Open http://127.0.0.1:4173. `python tools/web.py --export DIR` writes a static copy for hosting.

The site adds up visitors, key presses, time zones, visits, and clicks. It never records which keys were pressed or who clicked. The local server keeps the totals in `.local/world.json`, and a host has to provide the same `/api/world` and `/api/count`. `python tools/stats.py` prints the totals along with the downloads that GitHub counts.

## Design a switch

The modelled switches contain no recordings. `tools/switch_synth.py` treats a keystroke as a series of collisions: the stem landing, bouncing, and settling, plus a tactile bump, click bar, or spring where the design has one. Each one rings the keycap, housing, plate, and case.

1. Start the website with `python tools/web.py`.
2. In `tools/switches.json`, copy a switch you like and give it its own `id` and `name`. Use an original name, not a real product's.
3. Change its numbers, save, and return to the browser tab to hear it.
4. Send the JSON and the new pack in `library/modelled/`. `python tools/switch_synth.py your-id` makes the pack too.

## Record your keyboard

A recording is of a switch in one particular keyboard. The mount, plate, case, and keycaps all change the sound, so describe them. The [list of wanted switches](library/targets.csv) has ideas.

1. Start with a physical assembled keyboard and document the exact switch variant and build. Use a quiet room and a fixed microphone position and input gain. Save the raw recording and a photo of the board and switch as evidence of the capture.
2. For each of these key groups, capture three distinct presses and three distinct releases. Hold the key between the two events long enough to edit each into its own clip.

   | Group | Physical key |
   | --- | --- |
   | `regular` | Alphanumeric key, such as G |
   | `space` | Spacebar |
   | `enter` | Main Enter |
   | `backspace` | Backspace |
   | `modifier` | Modifier, such as Left Shift |
   | `navigation` | Navigation key, such as Left Arrow |

3. Save the 36 edited clips as 48 kHz mono 16-bit PCM WAV, each up to half a second. Use filenames such as `space-release-2.wav` with the pattern `<group>-<press|release>-<1|2|3>.wav`. Trim around each event with a few milliseconds of leading room tone. Preserve the transient and natural decay, keep gain consistent across takes, and avoid pitch shifts, compression, and noise gating.
4. Save a `recording.json` file alongside the WAVs. Use a unique lowercase ID for this build and recording session. Use `Unknown` for hardware details you cannot identify, and `None` when the board has no modifications.

   ```json
   {
     "id": "unique-build-session-id",
     "switchBrand": "Outemu",
     "switchModel": "Red",
     "switchFeel": "Linear",
     "switchMechanism": "Mechanical contact",
     "board": "Exact make, model, and revision",
     "mount": "Mount construction",
     "caseMaterial": "Case material",
     "plate": "Plate material",
     "keycaps": "Material and profile",
     "stabilizers": "Model and treatment",
     "mods": "Foam, tape, lube, or None",
     "microphone": "Microphone model",
     "setup": "Distance, position, desk surface, and reference keys",
     "recordedBy": "Recorder's preferred credit",
     "recordedOn": "2026-12-01",
     "license": "CC0-1.0",
     "soundTags": []
   }
   ```

5. Run the pack builder and import the result to check the sound and credits. Use **Add a recording** in **Settings**.

   ```sh
   python tools/recording_pack.py path/to/capture dist/packs
   ```

For a contribution to the bundled library, include evidence of the capture and grant CC0 1.0 or CC BY 4.0. Add `source` and `edits` to credit CC BY 4.0 or MIT audio. MIT packs also carry the full copyright and permission text in `licenseNotice`. Use `"Unknown"` for `recordedOn` when the recording date is undocumented. The build scripts bundle `.heykeys` files from `library/recordings/`.

## Pack format

The `.heykeys` container starts with ASCII `HEYKEY01`, a 32-bit little-endian metadata byte count, and the UTF-8 JSON metadata. It then contains 36 clips ordered by event (press, release), key group (table order), and take (1, 2, 3). Each clip has a 32-bit little-endian frame count followed by signed 16-bit little-endian mono PCM at 48 kHz. Both apps choose among the three recorded takes. Playback applies the user's volume and can overlap clips during fast typing.

A pack with `"mode": "typing-demo"` contains three excerpts in take order. The pack builder expects `typing-1.wav` through `typing-3.wav` for this mode. The apps play those clips only on key press, with the same pool for every key. For this mode, use genuine excerpts even when the source cannot identify specific keys and phases.

A pack with `"mode": "switch-preview"` stores nine clips in this order. The regular releases cover all key groups, and the regular presses cover any key without a dedicated clip.

1. `regular-press-1.wav` through `regular-press-3.wav`
2. `regular-release-1.wav` through `regular-release-3.wav`
3. `space-press-1.wav`, `enter-press-1.wav`, and `backspace-press-1.wav`

A pack with `"mode": "modelled"` uses the standard order with five takes instead of three, for 60 clips. Both apps read it.
