# Flow

## Install or update, from click to running app

1. `gui/window.rs enqueue` or `cli/main.rs install`
2. `core/ops.rs install`: helper present? `feed::latest`; `Store::conflicts`
3. `core/net.rs download`: into `~/.cache/gravity-launcher`, hashed while streaming
4. `core/ops.rs elevate`: `pkexec /usr/libexec/gravity-launcher/helper install APP`, with the file on standard input
5. polkit asks for the administrator password
6. `core/helper.rs install`: root check, parse the app name, `feed::latest` again
7. `core/store.rs install`: lock, clear `.staging`, conflict and downgrade check, copy and hash, compare
8. `core/archive.rs unpack`: into `.staging/tree`
9. `core/store.rs activate`: flush, move into place, switch `current`, write command, menu entry, icon
10. Versions other than the new one and the one before are deleted

Before step 9 nothing visible has changed. A failure in steps 1 to 8 leaves the installed version as it was. A failure in step 9 switches back to it.

## Other paths

- Rollback: `ops::rollback`, helper, `Store::rollback`: set `held`, then `activate` the other version.
- Remove: `ops::uninstall`, helper, `Store::uninstall`: delete files that are ours, then the app folder.
- Timer: `gravity-launcher-update.service` runs `gravity-launcher update --unattended` as root. `ops` sees it is root and calls the helper code directly, without pkexec.
