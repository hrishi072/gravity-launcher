<p align="center"><img src="packaging/io.github.hrishi072.GravityLauncher.svg" width="96" alt=""></p>
<h1 align="center">Gravity Launcher</h1>
<p align="center">Install and update Google Antigravity apps on openSUSE Tumbleweed.</p>
<p align="center">
  <a href="https://github.com/hrishi072/gravity-launcher/actions/workflows/ci.yml"><img src="https://github.com/hrishi072/gravity-launcher/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue" alt="License: GPL-3.0-or-later"></a>
</p>

![Gravity Launcher window with the three Antigravity apps](site/window-light.png)

Google's RPM repository for Antigravity stopped at version 1.23.2 and never had the IDE or the CLI. Gravity Launcher installs the current version of all three apps:

| App | Command |
|---|---|
| Antigravity | `antigravity` |
| Antigravity IDE | `antigravity-ide` |
| Antigravity CLI | `agy` |

> [!IMPORTANT]
> This is an independent project. It is not affiliated with or endorsed by Google. It contains no Google software: apps are downloaded from Google's servers to your computer, and Google's terms apply to them. Antigravity is a trademark of Google LLC.

## Install

```sh
sudo zypper addrepo https://hrishi072.github.io/gravity-launcher/gravity-launcher.repo
sudo zypper install gravity-launcher
```

The same commands work on x86_64 and ARM. zypper asks once whether to trust the signing key. Accept it if the fingerprint is:

```text
597E 66A1 6D37 5A53 2BEC  5DB0 C381 2E49 DFEF 12C0
```

`sudo zypper dup` then also updates Gravity Launcher itself. The RPM files are on the [releases page](https://github.com/hrishi072/gravity-launcher/releases) too. To check that one was built by this repository, run `gh attestation verify FILE --repo hrishi072/gravity-launcher`.

## Use

Open **Gravity Launcher** from the app menu, or use the terminal:

```sh
gravity-launcher status              # installed and available versions
gravity-launcher install desktop ide # also: cli
gravity-launcher update              # update everything that is installed
gravity-launcher rollback ide        # go back to the version before
gravity-launcher uninstall cli       # settings and projects are kept
gravity-launcher doctor              # look for problems
```

You are asked for the administrator password when something is installed or removed. Everything else runs as your user.

To update the apps automatically every day:

```sh
sudo systemctl enable --now gravity-launcher-update.timer
```

## How it works

1. It reads the update feeds that Google's own apps use. They list the newest version and its checksum.
2. It downloads the package as your user.
3. A small helper, started through polkit, asks Google for the checksum again, copies the package to a folder only root can write, and compares the two. It also refuses a version older than the installed one. A mismatch stops the install.
4. It unpacks into a new folder and switches one link. The version before stays on disk.

| What | Where |
|---|---|
| Apps | `/opt/gravity-launcher` |
| Commands | `/usr/local/bin` |
| Menu entries and icons | `/usr/local/share` |

It never replaces files that something else created. If another installer already put `antigravity` in `/usr/local/bin`, it stops and tells you.

The Chromium sandbox stays on. Google's own AppImage menu entry turns it off.

## Limits

- Google does not document these feeds and could change them. If that happens, installs stop with an error and installed apps keep working.
- Google publishes checksums, not signatures. They protect against damaged or swapped downloads, not against a compromise of Google's release servers.
- Only openSUSE Tumbleweed is tested. Other distributions with GTK 4.14, libadwaita 1.5 and polkit should work when built from source.

## Uninstall

Remove the apps first, then the launcher:

```sh
gravity-launcher uninstall desktop ide cli
sudo zypper remove gravity-launcher
```

## Build

Needs Rust 1.92 or newer. The container below has everything:

```sh
podman build -t gravity-launcher-build packaging
podman run --rm -v "$PWD:/src" gravity-launcher-build packaging/build-rpm.sh
```

The packages appear in `dist/`. See [CONTRIBUTING.md](CONTRIBUTING.md) for development.

## Documentation

[Architecture](docs/ARCHITECTURE.md) · [Decisions](docs/DECISIONS.md) · [Threat model](docs/THREAT.md) · [What can fail](docs/FAILURE.md) · [Testing](docs/TESTING.md) · [Security policy](SECURITY.md)

## Credits

[CraftLauncher](https://github.com/EricVogt93/artcraft-launcher) inspired the idea, and [opensnap/antigravity](https://github.com/opensnap/antigravity) showed the need. No code was taken from either.

## License

[GPL-3.0-or-later](LICENSE). The license covers Gravity Launcher, not the apps it installs.
