# Lackey

> 🌐 [中文](README.zh.md) · [日本語](README.ja.md)

Lackey is a free, open-source app for the Ulanzi Vibe Key (AU05). It lets you choose what the three keys and the knob do. It also controls the lights, noise reduction and power settings.

Lackey is based on [HaloKey](https://github.com/jiangzhuo/halokey) by jiangzhuo. It is a separate project, so please report problems with Lackey here and not to HaloKey.

Lackey is at an early stage. It works on Linux. On macOS, the keys and the knob work, but the halo and mouse output are not tested yet. Nobody has tested the Windows version with a real device.

![Keymap page](docs/screenshots/keymap-en.png)

## What it can do

- Give each key a different action for a press, a double press and a long press.
- Hold a key down until you press the button again. This is useful for push-to-talk.
- Send keys, mouse clicks, scrolling and pointer movement.
- Switch between apps and run macros.
- Open the halo, a round menu on the screen. Turn the knob to choose an item, then press the knob to run it.
- Use layers, so that one button can do more than one job.
- Set the lights, noise reduction, sleep time and auto power-off time.
- Show the battery level.

Some features depend on your system:

| Feature | Linux | macOS | Windows |
|---|---|---|---|
| Keys and knob | Works | Works | Not tested |
| Mouse output | Works | Not tested | Not tested |
| Halo menu | Works. On Wayland, the desktop decides where the menu appears | Not tested | Not tested |
| App switching | Works on X11. On Wayland, it only finds apps that run through XWayland | Not available yet | Not available yet |

## Install

| System | What to do |
|---|---|
| Linux | Follow [Install on Linux](docs/install-linux.md). It covers Debian, Ubuntu, Arch, CachyOS and Fedora |
| macOS | Follow [Install on macOS](docs/install-macos.md) |
| Windows | Download the `.msi` or `-setup.exe` file from the [latest release](https://github.com/yzhang2907/lackey/releases/latest) and run it |

## Use Lackey

Lackey starts without a window. Click its icon in the tray or menu bar, then choose Open settings.

To change a button:

1. Open the Keymap page and select a button.
2. Choose an action.
3. Click Save.

To make the top key hold Space until you press it again, select Top key, then Press. Choose Space, then choose Toggle hold.

Lackey must be running for your settings to work. Run only one copy at a time. If two copies run, each press counts twice.

On Linux, Lackey keeps your settings in `~/.config/lackey/keymap.json`. There are sample files in `docs/examples`. To try one, open the Settings page, find "Replace keymap" under "Keymap file", and click "Import file". This replaces your current keymap, so export it first if you want to keep it.

![Settings page](docs/screenshots/settings-en.png)

## Updates

Lackey does not look for updates. Download the new version from the [releases page](https://github.com/yzhang2907/lackey/releases/latest) and install it over the old one.

## Command line

You can also use the device from a terminal. These commands only read from the device:

```sh
cargo run -p lackey-cli -- list      # find the receiver
cargo run -p lackey-cli -- status    # show the battery level and whether the device is on
cargo run -p lackey-cli -- keys      # show the keys stored on the device
```

This command runs Lackey without a window. Quit the app before you use it.

```sh
cargo run -p lackey-cli -- run --config docs/examples/knob-moves-pointer.json
```

To see every command, run `cargo run -p lackey-cli -- --help`. Take care with `set-key`, because it changes the keys stored on the device. Write down the old value that it prints, so that you can put it back.

## Documentation

| # | Document | Content |
|---|---|---|
| 01 | [Architecture](docs/01-architecture.md) | How the code is organized, and the known risks |
| 02 | [Protocol Notes](docs/02-protocol-notes.md) | How the device talks to the computer |
| 03 | [Configuration Format](docs/03-config-format.md) | What goes in the keymap file |
| 04 | [Releasing](docs/04-releasing.md) | How to publish a new version |

If you want to change the code, read [AGENTS.md](AGENTS.md) for the project rules.

## Thanks

Lackey uses work from these projects. They all use the MIT license. The license texts are in [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

- [HaloKey](https://github.com/jiangzhuo/halokey) by jiangzhuo is the app that Lackey started from. Most of the code comes from it.
- [olanzi](https://github.com/MrCroxx/olanzi) by Croxx is a macOS app for the same device. Most of what Lackey knows about the device comes from its notes. Lackey also uses some of its code and tests, and a keymap format based on its format.
- [vibed](https://github.com/ihavespoons/vibed) by Ben Gittins is a macOS background service. It showed how the mouse, power, microphone, standby and light commands work.
- [Open VibeKey](https://github.com/palaemonboy/OpenVibeKey) by palaemonboy is a macOS app. The picture of the device in the settings window comes from it.

Lackey is a community project. Ulanzi and Kehwin did not make it and do not endorse it. Lackey does not contain or load any of their software.

## License

[MIT](LICENSE)
