# Pigment

A Bloxstrap-style Roblox launcher for Linux: settings, profiles, FastFlags and mods for Sober, without hand-editing JSON.

**[Website](https://pigmentlab.net/)** ·
**[Documentation](https://pigmentlab.net/guide.html)** ·
**[Install video](https://youtu.be/isQyiBBmBL0)** ·
**[Report a bug](https://github.com/SpeeNotPee/Pigment/issues/new/choose)**

<img src=".github/demo.gif" alt="Pigment demo: turn on GameMode, paste a FastFlags preset, enable a crosshair mod, switch profiles, then launch Roblox" width="940">

[Sober](https://sober.vinegarhq.org/) is the runtime that actually runs Roblox on
Linux. Roblox Player can't run under Wine (Hyperion anti-cheat blocks it), so Sober runs the Android version instead. It works well, and it
has a small settings window for the basics, but FastFlags, mods and switching
between setups mean editing JSON and copying files by hand. Pigment gives you a real
GUI on top of it: settings, profiles, FastFlags, mods, and one-click launching.

Pigment does **not** reimplement the runtime. It drives Sober as it is: reading and
safely rewriting its config, composing mods into its overlay, launching it, and
(opt in) becoming the `roblox://` handler so it can apply your profile first.

## Features

- **Settings** — a typed UI over every Sober config key.
- **Runtime status** — the installed Sober build, the Roblox client version it
  fetched, and a warning when a newer Sober refresh is out.
- **Profiles** — named main/alt/testing setups, applied one at a time; the active
  one is applied automatically when you launch.
- **FastFlags** — a validating JSON editor in Bloxstrap's exact format, so Windows
  presets paste straight in.
- **Mods** — file overlays via Sober's sanctioned `asset_overlay`, validated
  against the real Roblox APK asset tree. None are on until you turn them on.
  Roblox says replacing its files, like cursors and fonts,
  [violates its Terms](https://en.help.roblox.com/hc/en-us/articles/56300668614548),
  so that's at your own risk.
- **Default launcher** — opt-in, reversible takeover of the `roblox://` handler.

## Requirements

- The Sober Flatpak: `flatpak install flathub org.vinegarhq.Sober`
- GTK 4 (**≥ 4.12**) and libadwaita (**≥ 1.4**) at runtime; Rust **≥ 1.92** and
  Cargo to build.

> **Keep Sober updated.** VinegarHQ republishes Sober as periodic *refreshes*
> that keep the same version number (1.8.0 got a new one every few weeks, 1.9.0 got two within a day of coming out), and
> Roblox rejects clients that fall behind. Pigment's Home page tells you when
> your build is stale; `flatpak update org.vinegarhq.Sober` fixes it.

See [COMPATIBILITY.md](COMPATIBILITY.md) for a per-distribution breakdown
(Arch, CachyOS, EndeavourOS, Manjaro, SteamOS, Ubuntu, Debian, Mint, Pop!_OS).

## Install

### Arch - AUR

```sh
yay -S pigment-launcher
```

Don't want to compile it? `pigment-launcher-bin` is the same release, already
built by GitHub Actions from the release tag, so it needs no Rust toolchain.
`pigment-launcher-git` builds the latest `main`.

Works on Arch and its derivatives (CachyOS, EndeavourOS, Manjaro). See
[COMPATIBILITY.md](COMPATIBILITY.md) for per-distro notes.

Rather watch than read? Here's the whole Arch install, start to finish:

<a href="https://youtu.be/isQyiBBmBL0"><img src="https://img.youtube.com/vi/isQyiBBmBL0/maxresdefault.jpg" alt="Pigment Installation Guide for Arch Based Systems (YouTube)" width="560"></a>

### Arch — from source (PKGBUILD)

```sh
make dist
cd packaging
makepkg -si
```

### Debian, Ubuntu, Mint, Pop!_OS

There is no `.deb`, but one command does the whole source build and installs it
for your user, into `~/.local`. Run it again to update:

```sh
wget -qO- https://github.com/SpeeNotPee/Pigment/archive/refs/heads/main.tar.gz | tar xzm &&
  ./Pigment-main/packaging/install-debian.sh
```

It installs the apt build dependencies, **checks the GTK/libadwaita floors before
building** (so an unsupported release fails in seconds instead of minutes into
`cargo`), sets up rustup, then installs Pigment and optionally Sober. Add
`--prefix /usr` to install system-wide, or `--yes` to say yes to every question,
which also installs Sober. `--help` lists the flags.

Needs **Debian 13 (Trixie)**, **Ubuntu 24.04**, or newer — verified working on
Debian 13 and Ubuntu 26.04. Debian 13 and Ubuntu 24.04 need the rustup step
(their `rustc` is below the 1.92 floor); Ubuntu 26.04's packaged 1.93.1 is new
enough. See [COMPATIBILITY.md](COMPATIBILITY.md).

### Other distributions

No Flatpak, no `.deb`. With a C compiler, `make`, Rust 1.92+, and GTK 4.12+ and
libadwaita 1.4+ with their development files, this builds Pigment and installs it
for your user, no root needed:

```sh
wget -qO- https://github.com/SpeeNotPee/Pigment/archive/refs/heads/main.tar.gz | tar xzm &&
  make -C Pigment-main install PREFIX=$HOME/.local
```

Make sure `$HOME/.local/bin` is on your `PATH`, then run `pigmentlab`. To install
system-wide, run `make build && sudo make install PREFIX=/usr CARGO=true` inside
`Pigment-main`. `CARGO=true` stops it from compiling again as root.

## Layout

- `pigment-core` — all logic (config, mods, APK, profiles, protocol, Sober).
- `pigment` — the GTK4/libadwaita GUI (installs the `pigmentlab` binary).
- `pigment-launch` — the fast `roblox://` protocol handler.

## Uninstall

On Arch, remove the package. Anywhere else, run this in the source folder
(`Pigment-main`):

```sh
make uninstall PREFIX=$HOME/.local   # match your install PREFIX
```

What to do about your mods, your Sober settings and `roblox://` links is
[in the docs](https://pigmentlab.net/guide.html#uninstalling).

## Feedback & bug reports

Found a bug or have an idea? Please [open an issue](https://github.com/SpeeNotPee/Pigment/issues/new/choose).
There are templates for **bug reports** and **feature requests**. From inside the
app you can also use **Menu ▸ Report a Bug**, or **Menu ▸ About Pigment ▸ Report
an Issue**.

Questions go in [Discussions](https://github.com/SpeeNotPee/Pigment/discussions).
Want to help with the code? Start with [CONTRIBUTING.md](CONTRIBUTING.md).

When reporting a bug, include your Pigment version (Menu ▸ About Pigment), your
Sober version, and your distro/desktop.

## Legal

- Pigment is **unofficial** and is not affiliated with, endorsed by, or sponsored
  by Roblox Corporation or VinegarHQ. All trademarks belong to their respective
  owners.
- Using unofficial clients is at your own risk; you are responsible for complying
  with Roblox's Terms of Use.
- [Terms of Use](TERMS.md) · [Privacy Notice](PRIVACY.md) · [License (MIT)](LICENSE)

## License

MIT — see [LICENSE](LICENSE).
