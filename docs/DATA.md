# Data

There is no database and no config file.

| Structure | Shape | Read / written | Size | Trade-off |
|---|---|---|---|---|
| `App` enum | three fixed values | everywhere | 3 | Adding an app needs a release. In return, root can only act on known apps |
| `ReleaseId` | version triple and build number | compared on every check | 2 per app | Taken from the download address, the only place all three feeds share |
| `Release` | app, id, address, digest, format | made by `feed`, read by `net` and `store` | one per check | Lives in memory only, so a stale checksum cannot be reused |
| `Digest` enum | SHA-256 or SHA-512, fixed length | made by `feed`, compared by `net` and `store` | 32 or 64 bytes | A truncated checksum cannot be represented |
| Version folders | `/opt/gravity-launcher/APP/ID` | written by root, read by all | up to 2 per app, about 0.5 to 1 GB each | Disk space for instant rollback |
| `current` link | symlink to an ID | replaced by rename | 1 per app | Atomic, and no record that could disagree with the disk |
| `held` file | empty marker | written by rollback, removed by install | 1 per app | One bit, visible with `ls` |

Only the helper code writes under `/opt` and `/usr/local`. The user process writes only its own cache.
