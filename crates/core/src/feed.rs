//! Reads the update feeds that Google's own apps use.
//!
//! This is the trust anchor: whatever checksum this module returns is what
//! root will install. Every field is checked and anything unexpected is an
//! error, never a guess.

use crate::{
    app::{App, Arch},
    digest::Digest,
    error::{Error, Result},
    net,
    release::{Format, Release, ReleaseId},
};
use serde::Deserialize;

/// Feeds may only point at Google's Antigravity release storage.
const ALLOWED_PREFIXES: [&str; 2] = [
    "https://storage.googleapis.com/antigravity-public/",
    "https://edgedl.me.gvt1.com/edgedl/release2/j0qc3/antigravity/",
];

pub fn feed_url(app: App, arch: Arch) -> &'static str {
    match (app, arch) {
        // electron-updater builds this name from the channel `latest-<arch>`
        // and appends `-linux` or `-linux-arm64`, hence the doubled suffix.
        (App::Desktop, Arch::X64) => {
            "https://antigravity-hub-auto-updater-974169037036.us-central1.run.app/manifest/latest-x64-linux.yml"
        }
        (App::Desktop, Arch::Arm64) => {
            "https://antigravity-hub-auto-updater-974169037036.us-central1.run.app/manifest/latest-arm64-linux-arm64.yml"
        }
        (App::Ide, Arch::X64) => {
            "https://antigravity-ide-auto-updater-974169037036.us-central1.run.app/api/update/linux-x64/stable/latest"
        }
        (App::Ide, Arch::Arm64) => {
            "https://antigravity-ide-auto-updater-974169037036.us-central1.run.app/api/update/linux-arm64/stable/latest"
        }
        (App::Cli, Arch::X64) => {
            "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/linux_amd64.json"
        }
        (App::Cli, Arch::Arm64) => {
            "https://antigravity-cli-auto-updater-974169037036.us-central1.run.app/manifests/linux_arm64.json"
        }
    }
}

pub fn latest(app: App, arch: Arch) -> Result<Release> {
    parse(app, &net::get_text(feed_url(app, arch))?)
}

pub fn parse(app: App, text: &str) -> Result<Release> {
    let (url, digest, format, stated_version) = match app {
        App::Desktop => {
            let (url, sha512, version) =
                parse_electron_yaml(text).ok_or_else(|| bad(app, "expected one file with url and sha512"))?;
            (url, Digest::sha512_base64(&sha512), Format::AppImage, Some(version))
        }
        App::Ide => {
            #[derive(Deserialize)]
            struct Ide {
                url: String,
                sha256hash: String,
            }
            let m: Ide = serde_json::from_str(text).map_err(|e| bad(app, e))?;
            (m.url, Digest::sha256_hex(&m.sha256hash), Format::TarGzFolder, None)
        }
        App::Cli => {
            #[derive(Deserialize)]
            struct Cli {
                version: String,
                url: String,
                sha512: String,
            }
            let m: Cli = serde_json::from_str(text).map_err(|e| bad(app, e))?;
            (m.url, Digest::sha512_hex(&m.sha512), Format::TarGzFlat, Some(m.version))
        }
    };
    let digest = digest.ok_or_else(|| bad(app, "missing or malformed checksum"))?;

    let extension = if format == Format::AppImage { ".AppImage" } else { ".tar.gz" };
    let trusted = ALLOWED_PREFIXES.iter().any(|p| url.starts_with(p));
    // `..`, `?`, `#` and `%` have no place in these URLs. Rejecting them keeps
    // the prefix check meaningful.
    if !trusted || !url.ends_with(extension) || url.contains("..") || url.contains(['?', '#', '%', '\\']) {
        return Err(bad(app, format!("unexpected download address {url}")));
    }
    let id: ReleaseId = url
        .split('/')
        .find_map(|segment| segment.parse().ok())
        .ok_or_else(|| bad(app, "no version in the download address"))?;
    if stated_version.is_some_and(|v| v != id.version_string()) {
        return Err(bad(app, "the version and the download address disagree"));
    }
    // The IDE file name contains a space.
    Ok(Release { app, id, url: url.replace(' ', "%20"), digest, format })
}

fn bad(app: App, reason: impl ToString) -> Error {
    Error::Feed { app: app.name(), reason: reason.to_string() }
}

/// electron-updater's manifest is YAML, but always this flat shape. Reading
/// the four keys we need avoids a full YAML parser in a root process.
/// Returns (url, sha512, version) of the only entry under `files`.
fn parse_electron_yaml(text: &str) -> Option<(String, String, String)> {
    let mut version = None;
    let mut files: Vec<(String, Option<String>)> = Vec::new();
    for line in text.lines() {
        let nested = line.starts_with(' ');
        let line = line.trim();
        let clean = |v: &str| v.trim().trim_matches(['"', '\'']).to_owned();
        if let Some(v) = line.strip_prefix("- url:") {
            files.push((clean(v), None));
        } else if let Some(v) = line.strip_prefix("sha512:").filter(|_| nested) {
            files.last_mut()?.1 = Some(clean(v));
        } else if let Some(v) = line.strip_prefix("version:").filter(|_| !nested) {
            version = Some(clean(v));
        }
    }
    let [(url, Some(sha512))] = files.as_slice() else { return None };
    Some((url.clone(), sha512.clone(), version?))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Captured from the live feeds on 2026-12-26.
    const DESKTOP: &str = include_str!("../tests/feeds/desktop.yml");
    const IDE: &str = include_str!("../tests/feeds/ide.json");
    const CLI: &str = include_str!("../tests/feeds/cli.json");

    #[test]
    fn reads_the_real_feeds() {
        let d = parse(App::Desktop, DESKTOP).unwrap();
        assert_eq!(d.id.to_string(), "2.43.1-4643048328658944");
        assert!(d.digest.to_string().starts_with("sha512:a0a6af64b943f40e"));

        let i = parse(App::Ide, IDE).unwrap();
        assert_eq!(i.id.version_string(), "2.10.0", "must not report the VS Code version");
        assert!(i.url.ends_with("/Antigravity%20IDE.tar.gz"));

        let c = parse(App::Cli, CLI).unwrap();
        assert_eq!(c.id.version_string(), "1.6.4");
    }

    #[test]
    fn refuses_downloads_from_other_places() {
        for url in [
            "https://evil.example/antigravity-cli/1.6.4-1/a.tar.gz",
            "http://storage.googleapis.com/antigravity-public/1.6.4-1/a.tar.gz",
            "https://storage.googleapis.com/antigravity-public.evil/1.6.4-1/a.tar.gz",
            "https://storage.googleapis.com/antigravity-public/../evil/1.6.4-1/a.tar.gz",
            "https://storage.googleapis.com/antigravity-public/1.6.4-1/a.sh",
        ] {
            let json = format!(r#"{{"version":"1.6.4","url":"{url}","sha512":"{}"}}"#, "ab".repeat(64));
            assert!(parse(App::Cli, &json).is_err(), "{url} was accepted");
        }
    }

    #[test]
    fn refuses_missing_or_short_checksums() {
        let good = CLI.to_owned();
        let sha = "ec5844c3130cd78b";
        assert!(parse(App::Cli, &good.replace(sha, "")).is_err());
        assert!(parse(App::Desktop, &DESKTOP.replace("    sha512:", "    other:")).is_err());
        assert!(parse(App::Ide, &IDE.replace("sha256hash", "x")).is_err());
    }

    #[test]
    fn refuses_a_version_that_does_not_match_the_address() {
        assert!(parse(App::Cli, &CLI.replace("\"1.6.4\"", "\"9.9.9\"")).is_err());
    }
}
