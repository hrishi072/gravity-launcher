# FEATURE-001: First release

Goal: install and update Antigravity, the IDE and the CLI on Tumbleweed from one place.

Scope: window, command, rollback, optional timer, RPM, website.
Out of scope: accounts, app settings, other platforms, hosting Google's files.

Design: [ARCHITECTURE.md](../ARCHITECTURE.md), [DECISIONS.md](../DECISIONS.md).

## Log
- 2026-12-26: Compared the web page, two older endpoints and the feed inside the desktop app. The generic desktop endpoint still answers 2.0.6 while the current version is 2.43.1, so the app's own feed is used.
- 2026-12-26: Checked by hand that all three published checksums match the downloaded x86_64 files.
- 2026-12-26: Core, command line, window and packaging written.
- 2026-12-26: Review before release found nine defects, all fixed. See BUG-001 and BUG-002.
- 2026-12-26: End-to-end test passes with real packages. The check for the IDE's sandbox first gave a false alarm, because Electron names those processes differently; it now asks the kernel.
