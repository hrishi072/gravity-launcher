# Rollback

## One app, on a user's machine
`gravity-launcher rollback APP`, or "Switch to" in the window. Automatic updates skip the app until it is updated by hand. Check with `gravity-launcher status`.

## Gravity Launcher itself
Download the RPM of an earlier release and run `sudo zypper install --oldpackage FILE`. To stay on it, add `sudo zypper addlock gravity-launcher`. Installed apps are not affected, because the folder layout is the state.

## A change in this repository
1. `git revert COMMIT`. Do not rewrite `main`.
2. Run the checks in [TESTING.md](TESTING.md).
3. If a bad release is out, publish a fixed one with a higher version. Delete the bad release's files only if they are harmful.

Last known good: the newest tag with a green CI run.
