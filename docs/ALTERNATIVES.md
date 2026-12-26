# Alternatives

The larger choices, with what was given up. Short versions are in [DECISIONS.md](DECISIONS.md).

## Google's own RPM repository
- Gain: zypper handles everything, and no project like this is needed.
- Cost: it contains only the desktop app and stopped at 1.23.2. The current version is 2.43.1.
- Revisit if: it is updated again and gains the IDE and the CLI.

## Antigravity packages on the openSUSE Build Service
- Gain: zypper updates the apps with the system. Private users already publish the desktop app there, and one also the IDE (seen 2026-12-26).
- Cost: we would redistribute Google's binaries. The packages found had no CLI and no ARM build, and two of three were behind Google's version.
- Revisit if: Google allows redistribution or publishes there itself.

## Convert the packages into an RPM repository
- Gain: zypper would handle updates.
- Cost: hosting Google's binaries means redistributing them, and we have no permission for that. It also needs a signing key and a server.
- Revisit if: Google permits redistribution.

## Use Google's Debian repository and convert with alien
- Gain: Google signs that repository.
- Cost: converted packages carry Debian dependencies and scripts, and only some of the apps are there.
- Revisit if: the repository covers all three apps.

## Repair the shell script
- Gain: smallest change.
- Cost: it still scrapes a web page, has no checksum to compare, needs Python and runs entirely as root.
- Revisit if: never. The feeds are better in every respect.

## Flatpak
- Gain: sandboxing and one package for every distribution.
- Cost: an IDE and a terminal agent need the host's compilers, shells and files. The sandbox would have to be opened so far that little is left of it.
- Revisit if: Google publishes one.

## Install per user, without root
- Gain: no password, no helper, silent updates.
- Cost: every user installs separately. The maintainer asked for a system-wide install.
- Revisit if: users ask for it. `Store::under` already takes a root folder.
