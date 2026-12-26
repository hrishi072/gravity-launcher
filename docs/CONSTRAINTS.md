# Constraints

Hard rules for people and AI assistants working here. Stop and ask before breaking one.

## Never
- Never commit Google binaries, source, logos or icons.
- Never install a file whose checksum was not obtained from Google by the process that installs it.
- Never pass a checksum, URL or destination path to the privileged helper.
- Never add `--no-sandbox` or keep a setuid bit.
- Never pipe a download into a shell, in code or in documentation.
- Never overwrite or delete a file we did not create.
- Never delete user settings (`~/.config/Antigravity`, `~/.antigravity*`, `~/.gemini`).
- Never read, store or log credentials.

## Always
- Always fail closed: a missing or malformed checksum is an error.
- Always keep the previous version until the new one is active.
- Always record a new dependency in [DEPENDENCIES.md](DEPENDENCIES.md) with a reason.
- Always add a DECISIONS entry before a non-trivial change.

## Protected areas
`crates/core/src/{helper,store,archive,feed}.rs` and `packaging/*.policy` run as root or decide what root accepts. Changes need a test and a line-by-line read.

## Allow policy for AI tools
| Safe | Pause and read | Never automatic |
|---|---|---|
| Read files, run tests, format | New dependency, packaging, CI, many files at once | Secrets, force push, disabling a check, `rm -rf` |
| Search the code | New network host | Publishing a release that failed a check |
