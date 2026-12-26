# Assumptions and open questions

| # | Assumption | Status |
|---|---|---|
| 1 | The three feeds list the current stable versions | Verified 2026-12-26 against the download page |
| 2 | Published checksums match the x86_64 files | Verified 2026-12-26 by hand for all three |
| 3 | Google keeps the feed addresses stable | Unverified. Watched by a daily job |
| 4 | `AGY_CLI_DISABLE_AUTO_UPDATE=true` stops the CLI's own updater | Unverified. The name was found in the program. If it is ignored, the update attempt fails harmlessly, because the file belongs to root |
| 5 | Sign-in links return to the apps | Unverified. The link types are registered; it needs a real account |
| 6 | The aarch64 packages work | Unverified on hardware. CI builds the RPM and runs the CLI on ARM |
| 7 | SELinux in enforcing mode allows the apps | Unverified. Files get their default labels |
