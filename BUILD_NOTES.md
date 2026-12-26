# Build notes

Every version of HeyKeys and what went into it, newest first. The [website](https://heykeys.vercel.app/notes.html) shows these same notes.

## 0.3.3: The Mac catches up

26 December 2026, 9:45 pm IST · Windows and Mac

Everything that made 0.3.2 harder to break is now on the Mac too, after two days of trying it on a real MacBook. One more bug turned up there, and it is fixed. On Windows, this version does the same as 0.3.2.

### Fixed

- **The notch closes every time.** If the pointer left exactly across its bottom edge, the open notch stayed open. (Mac)
- **A swapped recording can’t crash it.** If a recording’s file was replaced by another kind while HeyKeys was open, playing it stopped the app. Now it plays the new one. (Mac)
- **Your typing is harder to overhear.** Each key has its own slight pitch, and it used to be the same on every computer. The pitches are now shared out among the keys anew each time HeyKeys starts, so a call gives away less. (Mac)
- **No other program can get inside.** One could load its own code into HeyKeys, and use its permission to hear your keys. macOS now stops that. (Mac)
- **An update can’t be cut in half.** Pressing Control-C at the wrong moment could leave you without the app. Now the update finishes first. (Mac)
- **Long names fit the menu bar.** A very long recording name is cut short there. (Mac)

### New

- **Links say where they go.** A recording’s links show the name of the website they open, and the ones that try to hide it aren’t links at all. (Mac)
- **Credit for added models.** A modelled switch that you add shows who made it, and its license. (Mac)

### Checked

- **41 automatic tests**, on every build
- **300 rounds of random clicks and keys** on the window and the notch
- **240 fast key presses**, about 30 a second, without a gap or a crackle (Mac)
- **5 presses of Control-C** in the middle of an update, which finished anyway (Mac)

### Good to know

- **Allow Input Monitoring again after updating.** HeyKeys has no paid Apple certificate, so macOS sees each version as a new app and asks again. (Mac)
- **Fn can be silent.** An app that uses the Fn key can keep it for itself, and then HeyKeys can’t hear it. (Mac)
- **Not tried yet.** We haven’t had a Mac with an Intel chip or one without a notch to test on. (Mac)

### Files

- [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.3/HeyKeys.exe), 7.3 MB (Windows)
- [HeyKeys-macOS.zip](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.3/HeyKeys-macOS.zip), 13.6 MB (Mac)
- [Every change to the code](https://github.com/ntbnaren7/heykeys/compare/v0.3.2...v0.3.3)

## 0.3.2: Harder to break

25 December 2026, 7:21 am IST · Windows

We attacked our own app the way a stranger would: with bad files, planted programs, and an ear on a call. This version closes what we found. The Mac version follows once it has been tried on a real Mac.

### Fixed

- **A swapped recording can’t crash it.** If a recording’s file was replaced by another kind while HeyKeys was open, playing it stopped the app. Now it plays the new one.
- **No key goes quiet.** When Windows lost track of a key coming up, the next press of that key made no sound. Now it always does.
- **Your typing is harder to overhear.** Each key has its own slight pitch, and it used to be the same on every computer. Somebody listening in on a call could use that to guess letters. The pitches are now shared out among the keys anew each time HeyKeys starts. It sounds the same to you.
- **It loads only Windows’ own files.** A bad file in the same folder, such as Downloads, could run inside HeyKeys. Now it is ignored.
- **The heykeys command can’t be fooled.** It could start a fake PowerShell from the folder you were in. Updating corrects the command by itself.
- **Never two at once.** If HeyKeys is already running as an administrator, a second one says so instead of starting too.

### New

- **Links say where they go.** A recording’s links show the name of the website they open, and the ones that try to hide it aren’t links at all.
- **Credit for added models.** A modelled switch that you add shows who made it, and its license.

### Checked

- **40 automatic tests**, on every build
- **300 rounds of random clicks and keys** on the window
- **6000 random messages** thrown at the running app, which kept going
- **47 planted libraries** beside the finished app, and it loaded none

### On the website

- **The counts are harder to fake.** One visitor can’t run them up with a script any more.
- **Only our own code runs.** The browser now refuses scripts from anywhere else.

### Files

- [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.2/HeyKeys.exe), 7.3 MB (Windows)
- [Every change to the code](https://github.com/ntbnaren7/heykeys/compare/v0.3.1...v0.3.2)

## 0.3.1: Keys that never freeze

24 December 2026, 9:16 pm IST · Windows and Mac

After the first Mac version, we tried to break it. Every button, look and setting was tried on a real MacBook, and what turned up is fixed here. Two of the problems could stop the app altogether.

### Fixed

- **Keys in the notch move every time.** In the Keyboard and Tester looks, a key went down for the first press and then stayed still. Now it goes down for every one. (Mac)
- **An accent no longer crashes the notch.** Opening it stopped the app if the chosen recording described itself with a word that starts with a letter like é. (Mac)
- **An odd file can’t hold up the start.** HeyKeys waited forever if its recordings folder held a pipe, a special kind of file that never ends. Anything that isn’t a normal file is now skipped.
- **The switch you see is the switch you hear.** If a recording’s file was deleted while HeyKeys was open, choosing it showed its name while the old switch kept playing. Now the old one stays chosen.
- **Old sounds leave the memory.** Choosing another switch frees the sound of the one before it.
- **Nothing is left half drawn.** Shadows under keys, the parts of the window behind a message, and Caps Lock in the notch’s player are redrawn cleanly.
- **VoiceOver keeps up.** It finds the notch after the window closes, and reads out why something didn’t work. (Mac)

### Checked

- **34 automatic tests**, on every build
- **450 rounds of random clicks and keys** on the window and the notch
- **71 real clicks and presses** through the finished Mac app
- **27 odd starts**, such as damaged settings and broken recordings

### Good to know

- **Allow Input Monitoring again after updating.** HeyKeys has no paid Apple certificate, so macOS sees each version as a new app and asks again. (Mac)
- **Not tried yet.** We haven’t had a Mac with an Intel chip or one without a notch to test on. (Mac)

### On the website

- **See it before you get it.** A new section shows HeyKeys on a MacBook and on a Windows PC, with every place it can live.
- **Build notes.** Every version, with what went into it.

### Files

- [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.1/HeyKeys.exe), 7.2 MB (Windows)
- [HeyKeys-macOS.zip](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.1/HeyKeys-macOS.zip), 13.6 MB (Mac)
- [Every change to the code](https://github.com/ntbnaren7/heykeys/compare/v0.3.0...v0.3.1)

## 0.3.0: Hello, Mac

24 December 2026, 7:38 pm IST · Windows and Mac

HeyKeys comes to the Mac, with a home that only a Mac has: the notch. It is the same app as on Windows, from the same code, so both sound alike and get new things together.

![The notch with the switch’s name, a volume slider, and buttons for the next switch](.github/notch-player.webp "Player")
![The notch with a small keyboard in it](.github/notch-keyboard.webp "Keyboard")
![The notch with a grid of coloured keycaps, one for each switch](.github/notch-tester.webp "Tester")

### New

- **It lives in the notch.** Pick one of three looks: Player has bars that jump with every key, Keyboard types along with you, and Tester puts every switch one click away. (Mac)
- **Or in the menu bar.** Choose it in Settings. Macs without a notch always use it. (Mac)
- **One line installs it.** Paste it into Terminal and HeyKeys opens by itself. (Mac)
- **The heykeys command, now on both.** `check`, `update`, `version`, `quit` and `uninstall` do the same on a Mac as on Windows. (Mac)
- **It explains before macOS asks.** To hear your keys, HeyKeys needs Input Monitoring. It says why first, and starts playing the moment you allow it. (Mac)
- **Open at login.** Turn it on in Settings, on macOS 13 or later. (Mac)
- **It works with VoiceOver.** Everything in the window and the notch can be read out and pressed. (Mac)

### Under the keycaps

- **One app for every Mac.** The download holds both the Apple silicon and the Intel version, for macOS 12 or later. (Mac)
- **Less memory to draw with.** The window and the notch share one way of putting pixels on the screen, which takes less than half the memory of the usual one. (Mac)
- **Both apps leave together.** One release now builds, tests and publishes Windows and Mac at the same time.

### On the website

- **It has an address.** The website is at [heykeys.vercel.app](https://heykeys.vercel.app).
- **It looks right on every screen**, with a layout of its own for computers, tablets and phones.

### Files

- [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.0/HeyKeys.exe), 7.2 MB (Windows)
- [HeyKeys-macOS.zip](https://github.com/ntbnaren7/heykeys/releases/download/v0.3.0/HeyKeys-macOS.zip), 13.6 MB (Mac)
- [Every change to the code](https://github.com/ntbnaren7/heykeys/compare/v0.2.0...v0.3.0)

## 0.2.0: One small file

24 December 2026, 4:32 pm IST · Windows

The first version you could download. The Windows app was written again from nothing in Rust. It is a single file that draws its own window, without a browser inside and without a graphics card.

![The HeyKeys window on Windows: the chosen switch and what it is built from, a tray with all 63 switches as keycaps, and the volume, tone and stereo settings](.github/window.webp "The window")

### New

- **A window you can play.** All 63 switches sit in a tray of keycaps. Click one to hear it, then type anywhere to use it. (Windows)
- **Find a sound by its name or its character.** Search for words like deep, bright or quiet, show one feel at a time, and keep favourites. (Windows)
- **A typing test** that keeps your best result. (Windows)
- **Your sound, your way.** Change the volume and tone, hear keys come back up, and hear the left and right of the keyboard in stereo. (Windows)
- **It stays out of the way.** Closing the window keeps HeyKeys playing from the tray by the clock, and it can start with Windows. (Windows)
- **Add real keyboards.** Open a `.heykeys` file to add a recording to the tray. (Windows)
- **One line installs it.** Paste it into PowerShell. The same line gives you the `heykeys` command to check, update, quit and uninstall. (Windows)
- **A welcome.** The first window asks you to press a few keys, and that’s the whole setup. (Windows)

### Under the keycaps

- **Everything is in the file.** All 63 switches are packed inside without losing any quality, and only the one you chose is unpacked.
- **Quiet when you are.** The sound switches itself off after a minute without a key, and nothing moves or redraws while you aren’t typing.

### Good to know

- **Windows may warn you** when you open the download, because the file isn’t code-signed. Choose More info, then Run anyway. (Windows)

### Files

- [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/download/v0.2.0/HeyKeys.exe), 7.2 MB (Windows)
- [Every change to the code](https://github.com/ntbnaren7/heykeys/commits/v0.2.0)

## Before 0.2.0: The first keystrokes

8 to 24 December 2026 · Built from source, never released

HeyKeys began as HeyClicks: two small apps that played recordings of real keyboards as you typed. Then came switches made from nothing but physics, a website to try them on, and a new name.

### New

- **The first apps.** One for Windows in C#, and one for the Mac in Swift. Both played ten recordings of real keyboards: Cherry MX, Everglide and Topre.
- **Sound without the wait.** The Windows app got its own fast path to the speakers, so a click lands with the key. (Windows)
- **53 switches that never existed.** Each is worked out from the collisions inside a switch: the stem lands, bounces and settles against the keycap, the housing, the plate and the case.
- **No two keys alike.** Every key has its own slight pitch, every press varies a little, and the same take never plays twice in a row.
- **A file for keyboard sounds.** The `.heykeys` format holds a keyboard’s clips, along with what it was built from and who recorded it.

### On the website

- **Try every switch in the browser**, with a typing test, a small desktop to type on, and a map of where people are typing.
- **Docs you can press**, run from a macropad with one key for each topic.

### Good to know

- **HeyClicks became HeyKeys** on 24 December 2026.
