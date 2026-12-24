<p align="center">
  <a href="https://heykeys.vercel.app"><img src=".github/hero.svg" width="100%" alt="HeyKeys. Make any keyboard sound like a mechanical one. Free and open source, for Windows and Mac."></a>
</p>

<p align="center">
  <a href="https://heykeys.vercel.app"><img src=".github/try.svg" height="56" alt="Try it in your browser"></a>
  <a href="#windows"><img src=".github/windows.svg" height="56" alt="Get it for Windows"></a>
  <a href="#mac"><img src=".github/mac.svg" height="56" alt="Get it for Mac"></a>
</p>

Press a key in any app, and HeyKeys plays a mechanical switch right with it.

- **63 switches.** 53 are modelled from scratch, and 10 are recordings of real keyboards.
- **Light.** A small native app that takes next to no processor time.
- **Private.** The app never goes online and never stores what you type.

## Get it

One line, and it’s installed.

### Windows

Windows 10 or 11, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.ps1 | iex
```

Or download [HeyKeys.exe](https://github.com/ntbnaren7/heykeys/releases/latest/download/HeyKeys.exe) and open it.

### Mac

macOS 12 or later, in Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.sh | bash
```

macOS asks you to allow Input Monitoring, so that HeyKeys can hear your keys. It asks again after every update.

## Where it lives

<p align="center">
  <img src=".github/computers.webp" width="100%" alt="HeyKeys in the notch of a MacBook, and its window on a Windows PC">
</p>

On Windows, it sits in the tray by the clock. On a Mac, you pick its home: the menu bar, or one of three in the notch.

| Player | Keyboard | Tester |
| :---: | :---: | :---: |
| <img src=".github/notch-player.webp" alt="The notch with the switch's name, a volume slider, and buttons for the next switch"> | <img src=".github/notch-keyboard.webp" alt="The notch with a small keyboard in it"> | <img src=".github/notch-tester.webp" alt="The notch with a grid of coloured keycaps, one for each switch"> |
| Bars that jump with every key | A keyboard that types along | Every switch, one click away |

## Commands

The install line also gives you these, in any new terminal:

| Type | To |
| :--- | :--- |
| `heykeys` | open it |
| `heykeys check` | look for an update |
| `heykeys update` | get the update |
| `heykeys version` | see which version you have |
| `heykeys quit` | close it completely |
| `heykeys uninstall` | remove every bit of it |

## Under the keycaps

It’s written in Rust, with no browser inside. HeyKeys draws its own window and mixes its own sound, and depends on nothing but `serde_json` and bindings to Windows and macOS.

Want to design a switch, record your keyboard, or improve the code? [Here’s how](CONTRIBUTING.md).

## License

[MIT](LICENSE). The recorded sounds come from [Mechvibes DX](https://github.com/hainguyents13/mechvibes) by Hải Nguyễn, by way of [Klonk](https://github.com/GiantRavens/klonk#real-recorded-keyboards), under [their own MIT license](library/MECHVIBES-LICENSE.txt).
