# Decisions

One entry per decision, newest last. Rejected options are kept on purpose;
[ALTERNATIVES.md](ALTERNATIVES.md) covers the larger ones in more depth.

## D-001: Read Google's update feeds instead of the download page
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   The existing shell installer scraped antigravity.google/download. The page moved to Astro and the script stopped finding any URL.
Options:   1) scrape the page better  2) use the update feeds Google's own apps call  3) hardcode versions in our repo  4) Google's own RPM repository
Chosen:    2
Why:       The feeds are small, structured and carry checksums. The page carries no checksum at all. The RPM repository stopped at 1.23.2 in 2026 while the current version is 2.43.1, and it has no IDE or CLI.
Trade-off: The feeds are undocumented, so Google may move them without notice.
Revisit if: a feed disappears, or Google brings its RPM repository up to date for all three apps.

## D-002: Install the desktop app from the AppImage, not the tarball
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   Google publishes both. The feed gives a SHA-512 for the AppImage only.
Options:   1) tarball without a checksum  2) AppImage with a checksum  3) .deb
Chosen:    2, unpacked at install time
Why:       An unverifiable download must not be installed as root. Unpacking removes the FUSE dependency and turns off the app's own updater, which would fail in a root-owned folder.
Trade-off: We carry a squashfs reader.
Revisit if: the feed starts listing the tarball.

## D-003: System-wide install through a small privileged helper
Date: 2026-12-26   Model: Claude Opus 5.6 (install scope chosen by the maintainer)
Context:   The maintainer asked for a whole-system install under /opt.
Options:   1) run the whole app as root  2) call sudo with shell commands  3) polkit plus a separate helper binary
Chosen:    3
Why:       The window, the downloader and their dependencies never run as root. The helper accepts an app name and a file, and nothing else.
Trade-off: One more binary and a polkit policy to ship.
Revisit if: a per-user install mode is requested.

## D-004: The helper fetches the checksum itself
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   The unprivileged process downloads the package. Any program running as the user could swap that file.
Options:   1) pass the checksum as an argument  2) helper downloads everything  3) helper asks Google for the checksum, then copies and checks the file
Chosen:    3. The file is passed as an open descriptor on standard input, so root opens no path the user chose
Why:       With 1, whoever controls the file also controls the checksum. With 2, root handles hundreds of megabytes of network input and progress reporting gets harder.
Trade-off: One extra small request per install.
Revisit if: Google signs its releases.

## D-005: Versioned folders with a `current` link
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   Updates must not break a running app, and must be reversible.
Options:   1) overwrite in place  2) versioned folders, swap one symlink
Chosen:    2
Why:       The swap is atomic, a crash leaves the old version working, and rollback is another swap.
Trade-off: Disk use, up to two versions per app.
Revisit if: app sizes grow enough for the second copy to hurt.

## D-006: Keep the Chromium sandbox on
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   The .desktop file inside Google's AppImage passes --no-sandbox. The IDE archive ships a setuid root helper.
Options:   1) copy Google's flags  2) keep the setuid helper  3) use user namespaces, no flag and no setuid bit
Chosen:    3
Why:       Tumbleweed allows unprivileged user namespaces, so the sandbox works without a setuid binary.
Trade-off: On a system with user namespaces disabled the apps refuse to start. `gravity-launcher doctor` reports it.
Revisit if: openSUSE restricts user namespaces.

## D-007: GTK 4 and libadwaita for the window
Date: 2026-12-26   Model: Claude Opus 5.6
Context:   The model for this project, CraftLauncher, uses egui.
Options:   1) egui  2) GTK 4 with libadwaita  3) Tauri
Chosen:    2
Why:       Native look, dark mode, scaling and screen reader support come from libraries Tumbleweed already ships. The binary stays small.
Trade-off: No Windows or macOS build, which this project does not need.
Revisit if: a non-GTK platform becomes a goal.

## D-008: Name and assets
Date: 2026-12-26   Model: Claude Opus 5.6 (name chosen by the maintainer)
Context:   The project must not look like a Google product or redistribute one.
Options:   1) a name containing "Antigravity"  2) an unrelated name  3) "Gravity Launcher"
Chosen:    3
Why:       Recognisable without using the trademark as our brand. The repository contains no Google code, binaries or logos. Icons are read from Google's package on the user's machine.
Trade-off: Search visibility depends on the description.
Revisit if: Google objects.

## D-009: GPL-3.0-or-later
Date: 2026-12-26   Model: Claude Opus 5.6 (chosen by the maintainer)
Context:   Public repository, reuse welcome.
Options:   1) MIT  2) Apache-2.0  3) GPL-3.0-or-later
Chosen:    3
Why:       Forks of a tool that runs as root should stay open to inspection.
Trade-off: Closed products cannot embed the code.
Revisit if: the core library becomes useful on its own.

## D-010: Signed packages in our own zypper repository
Date: 2026-12-26   Model: Claude Opus 5.6 (signing requested by the maintainer)
Context:   Users needed `--allow-unsigned-rpm` and had to repeat a long command to update Gravity Launcher.
Options:   1) signed RPM on the releases page only  2) zypper repository on GitHub Pages  3) openSUSE Build Service
Chosen:    2
Why:       zypper checks every package and updates it with the system. Pages is already in use, so there is no new account or server.
Trade-off: The signing key is a GitHub secret. The repository offers only the newest version; older ones stay on the releases page.
Revisit if: the package is accepted into openSUSE, or the key can move to hardware.

## D-011: Releases start with a signed tag
Date: 2026-12-26   Model: Claude Opus 5.6 (verified commits requested by the maintainer)
Context:   Anything published runs as root on other machines.
Options:   1) release by hand  2) release every push to main  3) release when a signed `v*` tag is pushed
Chosen:    3
Why:       One deliberate action by the maintainer starts it. The pipeline refuses unsigned tags and commits, mismatched versions and commits outside `main`.
Trade-off: Contributors need commit signing.
Revisit if: a second maintainer joins and releases need an approval.
