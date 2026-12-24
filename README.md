<div align="center">

<img src="web/logo.svg" width="112" alt="hey">

# HeyKeys

**Make any keyboard sound like a mechanical one.**

Free, open source, and built in Rust.

**[Try it in your browser](https://heykeys.vercel.app)**

<img src=".github/app.png" width="810" alt="The HeyKeys window, with 63 switches to pick from">

</div>

## Get it

Paste this into PowerShell on Windows 10 or 11:

```powershell
irm https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.ps1 | iex
```

Or download [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/latest/download/HeyKeys.exe) and open it. On a Mac, [build it from source](CONTRIBUTING.md#macos) for now.

## What you get

- **63 switches.** 53 are modelled from scratch, and 10 are recordings of real keyboards.
- **Sound in every app,** the moment you press a key.
- **Made to be light.** One 7 MB file that uses a few megabytes of memory and next to no processor time.
- **Private.** The app never goes online, and never stores what you type.

## Commands

| Type | To |
| --- | --- |
| `heykeys` | open it |
| `heykeys check` | look for an update |
| `heykeys update` | get the update |
| `heykeys version` | see which version you have |
| `heykeys quit` | close it completely |
| `heykeys uninstall` | remove it, with its settings and your added sounds |

## Built in Rust

The Windows app is written in Rust with no browser inside it. It draws its own window, mixes its own sound, and depends on nothing but `serde_json` and Microsoft's bindings to Windows. The Mac app is the same code with bindings to macOS, and isn't released yet.

## Contribute

Design a switch, record your keyboard, or improve the code. [CONTRIBUTING.md](CONTRIBUTING.md) shows how.

## License

[MIT](LICENSE). The recorded sounds come from [Mechvibes DX](https://github.com/hainguyents13/mechvibes) by Hải Nguyễn, by way of [Klonk](https://github.com/GiantRavens/klonk#real-recorded-keyboards), under [their own MIT license](library/MECHVIBES-LICENSE.txt).
