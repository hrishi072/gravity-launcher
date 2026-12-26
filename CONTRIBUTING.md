# Contributing

Thank you for helping. Small, focused pull requests are easiest to review.

## Set up

On openSUSE Tumbleweed:

```sh
sudo zypper install cargo gcc gtk4-devel libadwaita-devel
cargo test --workspace
cargo run -p gravity-cli -- status
cargo run -p gravity-gui
```

Installing apps needs the helper and the polkit policy, which only the RPM sets up. Test that in a container; see [docs/TESTING.md](docs/TESTING.md).

## Before you open a pull request

1. Read [docs/CONSTRAINTS.md](docs/CONSTRAINTS.md). Some rules are absolute.
2. Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
3. Add a [decision](docs/DECISIONS.md) for a non-trivial choice and a reason for each new [dependency](docs/DEPENDENCIES.md).
4. Use [Conventional Commits](https://www.conventionalcommits.org), one logical change per commit, without AI attribution lines.
5. [Sign your commits](https://docs.github.com/authentication/managing-commit-signature-verification). CI rejects commits that GitHub does not show as verified.

Contributions are accepted under GPL-3.0-or-later. Do not add Google code, binaries, logos or icons.

## Where to report

Problems with installing or updating belong here. Problems inside Antigravity belong to Google. Security problems: see [SECURITY.md](SECURITY.md).
