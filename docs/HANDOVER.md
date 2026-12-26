# HANDOVER

Read first: [CONSTRAINTS.md](CONSTRAINTS.md), [ARCHITECTURE.md](ARCHITECTURE.md)

## Latest session: 2026-12-26  (model: Claude Opus 5.6)
Done:
- Version 0.1.0: library, command, window, helper, RPM, update timer, website, CI.
- Independent review; all findings fixed (bugs/BUG-002.md).
- End-to-end test with Google's real packages: 30 checks, 0 failures. The window was clicked through in a container: install, cancel, remove. The timer service updated an app under systemd.
In progress:
- Nothing.
Broken or risky:
- See the unverified rows in ASSUMPTIONS.md. Most important: sign-in with a real account, and SELinux in enforcing mode.
Next:
- The manual list in TESTING.md on a real Tumbleweed machine.
- The maintainer rewrites defense/DEFENSE-gravity-launcher.md in their own words.
Do not touch:
- A real /opt and /usr/local during tests. Use the container.
- Commits: Conventional Commits, no AI attribution lines, GitHub noreply address.
