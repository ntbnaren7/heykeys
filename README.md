# HeyKeys

HeyKeys makes your keyboard sound like a mechanical one as you type, using modelled switches that contain no recorded audio, or recordings of physical keyboards. On Windows it uses Raw Input and event-driven WASAPI shared playback, and draws its own window, with no browser engine or graphics card involved. On macOS it uses Core Graphics and AVAudioEngine. Recording packs, playback, and settings are local. The app has no service dependency, telemetry, or typing history.

A recording represents a **switch installed in a specific keyboard build**. The mount, plate, case, caps, stabilizers, and modifications can change the sound of the same switch. Descriptions such as *thocky*, *clacky*, *smooth*, and *buttery* are optional sound tags. The switch model, feel, sensing mechanism, and mount each have their own metadata.

## Modelled switches

The 53 built-in modelled switches (23 linear, 15 tactile, and 15 clicky) are synthesized by `tools/switch_synth.py`. A keystroke is treated as a series of collisions: the stem landing, bouncing, and settling, plus a tactile bump, click bar, or spring where the design has one. Each collision excites damped resonators for the keycap, switch housing, plate, and case. The names and builds are original designs and do not represent any manufacturer's product.

Every switch has five presses and five releases for each of the six key groups. During playback the apps avoid repeating a take, give each key its own slight pitch, and vary pitch and loudness a little on every press.

To change a switch or add one, edit `tools/switches.json` and regenerate the packs. Python is the only requirement.

```sh
python tools/switch_synth.py               # all switches
python tools/switch_synth.py flint cricket # selected switches
```

## Recording coverage

The bundled library includes ten recorded switch and keycap combinations. Cherry MX Black, Blue, and Brown each come with ABS and PBT keycaps. Cherry MX Red comes with ABS. The library also includes Everglide Crystal Purple, Everglide Oreo, and Topre Purple Hybrid with PBT keycaps. Each pack contains three regular presses, three releases, and dedicated presses for Space, Enter, and Backspace.

Hải Nguyễn recorded these samples for [Mechvibes DX](https://github.com/hainguyents13/mechvibes). [Klonk](https://github.com/GiantRavens/klonk#real-recorded-keyboards) extracted the key events, and HeyKeys selected nine clips per recording and resampled them to 48 kHz. **About this switch** includes the source and full [MIT license notice](library/MECHVIBES-LICENSE.txt) for every pack.

The [recording backlog](library/targets.csv) starts with Outemu Red, Blue, and Brown in the original Tecware Phantom. It tracks Outemu dustproof and low-profile variants separately.

The format also supports silent, long-pole, low-profile, magnetic, optical, and other switches, including vintage designs. Record the same switch on different mounts and builds to hear how those configurations differ. Hold the microphone, surface, and input gain constant for comparable captures.

## Install on Windows

Paste this into PowerShell on 64-bit Windows 10 or 11. It needs no administrator.

```powershell
irm https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.ps1 | iex
```

| Command | What it does |
|---|---|
| `heykeys` | Opens HeyKeys |
| `heykeys version` | Shows the version you have |
| `heykeys check` | Looks for an update |
| `heykeys update` | Gets the update |
| `heykeys quit` | Closes HeyKeys completely |
| `heykeys uninstall` | Removes HeyKeys, its settings, your added recordings, and what Windows noted about it in your account |
| `heykeys help` | Lists these commands |

The app itself never connects to the internet. Only the installer, `heykeys check`, and `heykeys update` do, to read this repository's releases.

## Build and run

Install Python 3.10 or later. Python generates the app icon and packages recordings during development. The installed apps use native playback.

### Web

The website lets people try every switch, take a timed typing test, watch a demo, and download the Windows app. **Help me choose** runs a blind comparison of eight switches.

```sh
python tools/web.py
```

Open `http://127.0.0.1:4173`. After you edit `tools/switches.json`, return to the browser tab and the edited switches regenerate. The page plays sounds only while it has focus, so global playback still needs a desktop app. `python tools/web.py --export DIR` writes a static copy for hosting.

The Windows download appears when `dist/windows/HeyKeys.exe` exists, so build the app first. The world section counts visitors, key presses, and time zones through `/api/world`, and never records which keys were pressed. The local server keeps the totals in `.local/world.json`. A static copy needs a host that provides the same endpoint; without one, the section says that the count is unavailable.

### Windows

Build it yourself, or [install it](#install-on-windows). Install [Rust](https://rustup.rs), then use PowerShell on Windows 10 or 11. Rust needs the Visual Studio C++ build tools, or its GNU toolchain with `rustup component add llvm-tools`.

```powershell
.\app\build.ps1
```

Open `dist/windows/HeyKeys.exe`. It is one file, and everything in it works offline. Search or filter the switches, click one to hear it, and type anywhere to use it. **Play across Windows** turns the sound in other apps on or off. **Volume**, **Tone**, **Sound on release**, and **Left and right in stereo** change playback, and **Settings** has **Start with Windows**. Closing the window keeps HeyKeys playing from the system tray: click the icon to open it again, or right-click it to pause or quit.

The previous Windows app, written in C#, is still in `windows/` and builds with `.\windows\build.ps1`.

To see the desktop designs for Mac and Windows in a browser, run `python tools/preview.py` and open http://127.0.0.1:4174.

### macOS

Install the Xcode Command Line Tools. The universal app targets macOS 12 or later on Apple Silicon and Intel.

```sh
bash macos/build.sh
open "dist/macos/HeyKeys.app"
```

Built-in switches are included in the app bundle and ready to preview. For global playback, turn on **Play sounds while typing**. In **System Settings → Privacy & Security → Input Monitoring**, allow HeyKeys and reopen it if macOS asks. On macOS 12, use **System Preferences → Security & Privacy → Privacy**.

The local macOS bundle uses an ad hoc signature. Developer ID signing and notarization are needed for normal Gatekeeper acceptance of public downloads.

On Windows, use **Add a recording** in **Settings**. On macOS, use **Import custom recording…** from the menu bar.

## Make a recording pack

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

5. Run the pack builder and import the result to check the sound and credits.

   ```sh
   python tools/recording_pack.py path/to/capture dist/packs
   ```

For a contribution to the bundled library, include evidence of the capture and grant CC0 1.0 or CC BY 4.0. Add `source` and `edits` to credit CC BY 4.0 or MIT audio. MIT packs also carry the full copyright and permission text in `licenseNotice`. Use `"Unknown"` for `recordedOn` when the recording date is undocumented. Both desktop build scripts bundle `.heykeys` files from `library/recordings/`.

## Pack format

The `.heykeys` container starts with ASCII `HEYKEY01`, a 32-bit little-endian metadata byte count, and the UTF-8 JSON metadata. It then contains 36 clips ordered by event (press, release), key group (table order), and take (1, 2, 3). Each clip has a 32-bit little-endian frame count followed by signed 16-bit little-endian mono PCM at 48 kHz. Both apps choose among the three recorded takes. Playback applies the user's volume and can overlap clips during fast typing.

A pack with `"mode": "typing-demo"` contains three excerpts in take order. The pack builder expects `typing-1.wav` through `typing-3.wav` for this mode. The apps play those clips only on key press, with the same pool for every key. For this mode, use genuine excerpts even when the source cannot identify specific keys and phases.

A pack with `"mode": "switch-preview"` stores nine clips in this order. The regular releases cover all key groups, and the regular presses cover any key without a dedicated clip.

1. `regular-press-1.wav` through `regular-press-3.wav`
2. `regular-release-1.wav` through `regular-release-3.wav`
3. `space-press-1.wav`, `enter-press-1.wav`, and `backspace-press-1.wav`

A pack with `"mode": "modelled"` uses the standard order with five takes instead of three, for 60 clips. Both apps read it.

## License

HeyKeys source code is available under the [MIT License](LICENSE). A recording's license and credits are shown in **Sound details**.
