# HANDOVER

Read first: CONSTRAINTS.md, DECISIONS.md

## Latest session: 2026-12-26  (model: Claude Opus 5.6)
Done:
- Core library: feeds, download, checksum, unpacking, versioned install, rollback, uninstall, privileged helper. 14 tests pass.
- CLI source written (`crates/cli`). It compiles.
In progress:
- Paused by the maintainer before the CLI was run for the first time.
Broken or risky:
- `./target/debug/gravity-launcher` was not found after the build. This cargo may use another output folder; use `cargo run -p gravity-cli --` or check `cargo metadata`.
- Clippy warns about `unwrap` in tests and one needless borrow in `store.rs`.
- No real Google package has gone through our installer yet, only synthetic ones.
- Unverified: `AGY_CLI_DISABLE_AUTO_UPDATE=true` really stops the CLI's self-update.
Next:
- Run the CLI, then test install, update, rollback and uninstall end to end in the Tumbleweed container (`packaging/Containerfile`, image `localhost/tw-rust-gtk`).
- GTK window, polkit policy, desktop file, systemd timer, RPM spec.
- Remaining docs, README, website in `site/`, CI, review, publish.
Do not touch:
- The maintainer's real /opt and /usr/local. Test in the container.
- Commits: Conventional Commits, no AI attribution lines, GitHub noreply address.
