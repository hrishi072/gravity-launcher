# What can fail

| Dependency | Slow, down, wrong or empty | What the user sees |
|---|---|---|
| Update feed | Down or slow: stops after 30 seconds | "could not reach HOST". Installed apps keep working |
| Update feed | Changed format | "feed was not understood". Nothing is installed on a guess |
| Download | Interrupted | Starts again next time. Partial files are deleted |
| Download | Slower than one hour in total | Stops with a network error |
| Download | Wrong content | "checksum mismatch", nothing installed |
| Release published between download and install | Checksums differ | "checksum mismatch". Trying again works |
| Package layout | Program renamed, as in 2.42.0 | "was not found inside". The old version stays active |
| polkit | No agent, or the prompt is dismissed | "permission was not granted". The download is kept for the next try |
| Disk full | Copy or unpack fails | An I/O error. The old version stays, leftovers are cleared on the next run |
| Power loss | At any step | `current` points to a complete version. Leftovers are cleared on the next run |
| Another install running | Lock is taken | "another install or update is running" |
| User namespaces disabled | Antigravity does not start | `gravity-launcher doctor` names the cause |
| Proxy-only network | The helper does not see the user's proxy settings | The install step fails with "could not reach". Not supported yet |

First limit we expect to hit: Google changing a feed. The scheduled CI job reads the live feeds every day and fails when that happens, so we should know before most users do.

An app that stays open through two updates can lose the files it was started from. Restarting it fixes that.
