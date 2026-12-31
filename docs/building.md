# Building Wavelodia

You need [Rust](https://rustup.rs) 1.95 or newer. When you're done, `wavelodia-gui` and `wavelodia` are in `target/release`.

## Linux

```
sudo apt install gcc pkg-config libasound2-dev      # Debian, Ubuntu
sh scripts/build.sh
```

If something is missing, the script tells you which packages to install on Fedora and Arch.

- The window works on Wayland and X11. X11 needs `libxkbcommon-x11`.
- Sound goes through ALSA. With PipeWire or PulseAudio, you need `pipewire-alsa` or `libasound2-plugins`.
- **Open** and **Export** use your desktop's own dialogs, through xdg-desktop-portal or zenity.

`sh scripts/package.sh` makes an archive with an installer that installs it for your own user.

## Windows

```
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

You don't need anything but Rust. If you have Visual Studio's C++ build tools, plain `cargo build --release` should work as
well. If you don't, run `rustup override set stable-x86_64-pc-windows-gnu` once in this folder before you use `cargo`
yourself.

## macOS

```
xcode-select --install        # Apple's compiler, if you don't have it
sh scripts/build.sh
```

`sh scripts/package-mac.sh` makes a `.zip` with `Wavelodia.app` for both Apple and Intel processors. It needs both of them in Rust:
`rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

## Without the window or a sound card

```
cargo build --release --no-default-features --features play     # no window
cargo build --release --no-default-features                     # no window and no sound card
```

[CONTRIBUTING.md](../CONTRIBUTING.md) explains how the code is laid out and how to test it.
