use std::{io, path::PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not reach {host}: {reason}")]
    Network { host: String, reason: String },
    #[error("Google's update feed for {app} was not understood: {reason}")]
    Feed { app: &'static str, reason: String },
    #[error("checksum mismatch: the downloaded file is damaged or was tampered with. Nothing was installed")]
    Checksum,
    #[error("the package could not be unpacked: {0}")]
    Archive(String),
    #[error("{} already exists and was not created by Gravity Launcher. Remove or rename it, then try again", .0.display())]
    Conflict(PathBuf),
    #[error("{0} is not installed")]
    NotInstalled(&'static str),
    #[error("there is no earlier version of {0} to go back to")]
    NoPrevious(&'static str),
    #[error(
        "Google's feed offers {0}, which is older than the installed version. Nothing was changed. To go back on purpose, remove the app and install it again"
    )]
    Downgrade(String),
    #[error("another install or update is running. Wait for it to finish, then try again")]
    Busy,
    #[error("administrator permission was not granted. Nothing was changed")]
    NotAuthorized,
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Helper(String),
    #[error("this computer's processor type ({0}) is not supported by Antigravity")]
    UnsupportedArch(&'static str),
    #[error("{context}: {source}")]
    Io { context: String, source: io::Error },
}

/// Attaches a human-readable action to an I/O error.
pub trait IoContext<T> {
    fn ctx(self, context: impl FnOnce() -> String) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn ctx(self, context: impl FnOnce() -> String) -> Result<T> {
        self.map_err(|source| Error::Io { context: context(), source })
    }
}
