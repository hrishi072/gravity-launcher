# Testing

A change is done when these pass and the output was read.

| Check | Command | Pass looks like |
|---|---|---|
| Format | `cargo fmt --all --check` | no output |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` | no warnings |
| Unit and lifecycle | `cargo test --workspace` | `0 failed` on every line |
| Live feeds | `cargo test -p gravity-core --test live -- --ignored --nocapture` | six lines with versions |
| RPM | `podman run --rm -v "$PWD:/src" gravity-launcher-build packaging/build-rpm.sh` | three packages in `dist/` |
| End to end | see below | `failures: 0` |

## End to end

Installs the RPM on a clean Tumbleweed container, then installs, updates, rolls back and removes Google's real packages through pkexec. It also starts both desktop apps. Never run it on a real system.

```sh
podman build -t gl-e2e tests
podman run --rm --privileged -v "$PWD:/src:ro" gl-e2e sh -c \
  'zypper -n install --allow-unsigned-rpm /src/dist/gravity-launcher-[0-9]*.x86_64.rpm && /src/tests/e2e.sh'
```

Optional: mount a folder with already downloaded packages at `/seed` to save about 450 MB.

## By hand, before a release

1. Open Gravity Launcher from the app menu.
2. Install Antigravity IDE. Decline the password once: the message must say nothing was changed. Try again and accept.
3. Click Open. The editor starts and has its own icon in the dock.
4. Sign in to Antigravity. The browser must return to the app.
5. Remove it. Your settings must still be there after a new install.
