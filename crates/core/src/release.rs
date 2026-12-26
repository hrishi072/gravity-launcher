use crate::{app::App, digest::Digest};
use std::{cmp::Ordering, fmt, str::FromStr};

/// `2.43.1-4643048328658944`: a version and Google's build number. Every
/// download URL contains one, for all three apps, so it is the one identifier
/// we can compare across feeds. (The IDE feed's own version field is the
/// VS Code version it is based on, not the IDE version.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReleaseId {
    pub version: [u32; 3],
    pub build: u64,
}

impl ReleaseId {
    /// True when `self` should replace `installed`. Build numbers are not
    /// ordered in time, so a different build of the same version counts as an
    /// update, while a lower version never does. The latter blocks a replayed
    /// old feed from downgrading users.
    pub fn supersedes(&self, installed: &ReleaseId) -> bool {
        match self.version.cmp(&installed.version) {
            Ordering::Greater => true,
            Ordering::Equal => self.build != installed.build,
            Ordering::Less => false,
        }
    }

    pub fn version_string(&self) -> String {
        let [a, b, c] = self.version;
        format!("{a}.{b}.{c}")
    }
}

impl fmt::Display for ReleaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.version_string(), self.build)
    }
}

impl FromStr for ReleaseId {
    type Err = ();

    /// Strict: digits and dots only. The result becomes a folder name that
    /// root creates, so nothing path-like may pass.
    fn from_str(s: &str) -> Result<Self, ()> {
        fn num<T: FromStr>(s: &str) -> Result<T, ()> {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                return Err(());
            }
            s.parse().map_err(|_| ())
        }
        let (version, build) = s.split_once('-').ok_or(())?;
        let mut parts = version.split('.');
        let mut next = || num(parts.next().ok_or(())?);
        let version = [next()?, next()?, next()?];
        if parts.next().is_some() {
            return Err(());
        }
        Ok(ReleaseId { version, build: num(build)? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// gzip-compressed tar with a single top-level folder to strip.
    TarGzFolder,
    /// gzip-compressed tar with files at the top level.
    TarGzFlat,
    AppImage,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub app: App,
    pub id: ReleaseId,
    pub url: String,
    pub digest: Digest,
    pub format: Format,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> ReleaseId {
        s.parse().unwrap()
    }

    #[test]
    fn newer_versions_and_rebuilds_are_updates_but_older_versions_are_not() {
        assert!(id("2.10.0-1").supersedes(&id("2.9.9-9")));
        assert!(id("2.10.0-1").supersedes(&id("2.10.0-2")));
        assert!(!id("2.10.0-1").supersedes(&id("2.10.0-1")));
        assert!(!id("2.9.0-9").supersedes(&id("2.10.0-1")));
    }

    #[test]
    fn rejects_anything_that_is_not_a_plain_release_id() {
        for bad in [
            "",
            "1.2.3",
            "1.2-3",
            "1.2.3.4-5",
            "../1.2.3-4",
            "1.2.3-4/..",
            "+1.2.3-4",
            "1.2.3-",
            "1.2.3-99999999999999999999999",
        ] {
            assert!(bad.parse::<ReleaseId>().is_err(), "{bad} was accepted");
        }
    }
}
