# Dependencies

Direct dependencies only. Exact versions are pinned in `Cargo.lock`.

| Crate | Why | Linked into the root helper |
|---|---|---|
| ureq, rustls | HTTPS without an async runtime or system OpenSSL | yes |
| serde, serde_json | Reading two of the feeds | yes |
| sha2 | Checksums | yes |
| data-encoding | Checksums arrive as hex and base64 | yes |
| flate2, tar | IDE and CLI packages | yes |
| backhand | The squashfs image inside the AppImage. Decompression uses the C libraries zstd and liblzma | yes |
| rustix | `geteuid`, atomic swap and disk flush without unsafe code | yes |
| thiserror | Error messages | yes |
| clap | Command line parsing | no |
| gtk4, libadwaita | The window. Maintained by the gtk-rs project | no |
| async-channel | Passing events to the GTK main loop | no |
| tempfile | Tests only | no |

The YAML feed is read with a few lines of our own instead of a YAML crate, because the shape is fixed and the code runs as root.

## Secrets
None. The project has no keys or tokens. CI uses the short-lived token GitHub creates for each run.
