# Architecture

```text
   user session                          |  root
                                         |
 gravity-launcher-gui   gravity-launcher |
          \                /             |
           gravity-core::ops             |
        feed -> net::download            |
                  |                      |
        ~/.cache/gravity-launcher/file --|--> helper (through pkexec)
                                         |      feed    asks Google again
                                         |      store   copy, compare checksum
                                         |      archive unpack
                                         |      store   switch `current`
                                         |         |
                                         |      /opt/gravity-launcher
                                         |      /usr/local/{bin,share}
```

The vertical line is the trust boundary. Nothing that crosses it is believed: the app name is parsed into a closed set, and the file arrives already open, is copied and then checked.

| Part | Owns |
|---|---|
| `crates/core/src/feed.rs` | Google's feeds: addresses, parsing, which download hosts are allowed |
| `crates/core/src/net.rs` | HTTPS, size and time limits, download with checksum |
| `crates/core/src/archive.rs` | Unpacking tar.gz and AppImage safely |
| `crates/core/src/store.rs` | Installed state, switching versions, menu entries, conflicts |
| `crates/core/src/helper.rs` | The only code path from user to root |
| `crates/core/src/ops.rs` | Install, update, rollback and remove as the user sees them |
| `crates/core/src/doctor.rs` | Problem checks |
| `crates/cli`, `crates/gui` | Presentation only |
| `packaging/` | RPM spec, polkit policy, update timer, build image |
| `site/` | The website, published by GitHub Pages |

Outside input enters in three places: Google's feeds, the package content, and the helper's arguments. See [THREAT.md](THREAT.md).

More: [FLOW.md](FLOW.md), [DATA.md](DATA.md), [FAILURE.md](FAILURE.md).
