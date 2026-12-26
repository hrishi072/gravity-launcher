# Threat model

The valuable target is the helper, because it runs as root.

| Actor | Worst realistic attempt | What stops it |
|---|---|---|
| Program running as the user | Call the helper with a malicious package | The helper gets the checksum from Google itself and compares its own copy |
| Same | Swap the file during the install | Root copies first, then checks and unpacks the copy |
| Same | Make root open a private file, a pipe or an odd app name | The package arrives as an open file, never as a path. Regular files only, closed set of names |
| Same | Start installs without the user | polkit asks for the administrator password |
| Network attacker | Change a feed or a package | HTTPS only, no redirects, checksum |
| Someone who can alter a feed answer | Point to another server | Only two Google release locations are accepted |
| Same | Replay an old feed to downgrade | The helper refuses a version lower than the installed one |
| Malformed package | Escape its folder, plant setuid programs, fill the disk | Unsafe paths are refused. No link may sit below another link or climb after descending. Only the executable bit is kept, size and count limits |
| Another local user | Block installs by holding the lock | Only root can open the lock file |
| Someone who can alter our website or a mirror | Serve a changed Gravity Launcher package | Packages and repository metadata are signed, and zypper refuses anything else |
| Another installer | Lose or be overwritten by our files | We stop on files we did not create |
| Compromised crate | Run code as root | Few direct dependencies, `Cargo.lock`, offline builds, GTK and clap are not linked into the helper |

## Known gaps

- Google does not sign releases. If Google's feed servers are compromised, we would install what they serve.
- The feed and the package come from the same company over the same mechanism, so the checksum is not an independent proof.
- polkit remembers the password for a few minutes. In that time another program in the session can trigger an install, but only of a genuine Google release. It can also remove an app or switch its version.
- The package signing key is a GitHub secret that only jobs for `v*` tags can read. Whoever controls the GitHub account can create such a tag and therefore sign packages. The first download of the key is protected by HTTPS and by the fingerprint in the README, both of which come from GitHub.
- Installed apps run with the user's full rights. That is Google's software and outside this project.
