//! What the CLI and the window call. Runs as the user, except when the whole
//! program was started by root (the optional update timer does that).

use crate::{
    app::{App, Arch},
    digest::Digest,
    error::{Error, IoContext, Result},
    feed, helper, net,
    release::{Release, ReleaseId},
    store::Store,
};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

const HELPER: &str = "/usr/libexec/gravity-launcher/helper";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Checking,
    Downloading { done: u64, total: Option<u64> },
    Installing,
}

pub fn latest(app: App) -> Result<Release> {
    feed::latest(app, Arch::current()?)
}

/// Downloads and installs the newest release, whether or not the app is
/// already installed.
pub fn install(app: App, progress: &dyn Fn(Progress), cancel: &AtomicBool) -> Result<Release> {
    progress(Progress::Checking);
    require_helper()?;
    let release = latest(app)?;
    // Fail before a long download, not after it.
    if let Some(path) = Store::system().conflicts(app).into_iter().next() {
        return Err(Error::Conflict(path));
    }

    let dir = cache_dir()?;
    fs::create_dir_all(&dir).ctx(|| format!("could not create {}", dir.display()))?;
    let package = dir.join(format!("{app}-{}", release.id));
    // A finished download survives a declined password prompt.
    if !matches(&package, &release.digest) {
        remove_old_downloads(&dir, app);
        let report = |done, total| progress(Progress::Downloading { done, total });
        net::download(&release.url, &package, &release.digest, &report, cancel)?;
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }

    progress(Progress::Installing);
    let file = File::open(&package).ctx(|| "could not open the download".into())?;
    if is_root() {
        helper::install(&Store::system(), app, file)?;
    } else {
        elevate("install", app, file.into())?;
    }
    let _ = fs::remove_file(&package);
    Ok(release)
}

pub fn uninstall(app: App) -> Result<()> {
    if is_root() {
        return Store::system().uninstall(app);
    }
    elevate("uninstall", app, Stdio::null())
}

pub fn rollback(app: App) -> Result<()> {
    if is_root() {
        return Store::system().rollback(app).map(drop);
    }
    elevate("rollback", app, Stdio::null())
}

pub fn is_root() -> bool {
    rustix::process::geteuid().is_root()
}

/// Checked up front, so a broken setup is reported before a long download.
fn require_helper() -> Result<()> {
    if is_root() || Path::new(HELPER).exists() {
        return Ok(());
    }
    Err(Error::Helper(format!("{HELPER} is missing. Reinstall the gravity-launcher package")))
}

/// Drops downloads of releases that were never installed, except a partial
/// file that another running process is still writing.
fn remove_old_downloads(dir: &Path, app: App) {
    let is_old = |name: &str| {
        name.strip_prefix(app.slug())
            .and_then(|n| n.strip_prefix('-'))
            .is_some_and(|id| id.trim_end_matches(".part").parse::<ReleaseId>().is_ok())
    };
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_str().is_some_and(is_old) {
            let path = entry.path();
            if File::open(&path).is_ok_and(|f| f.try_lock().is_ok()) {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn elevate(action: &str, app: App, input: Stdio) -> Result<()> {
    require_helper()?;
    let output = Command::new("pkexec")
        .arg(HELPER)
        .args([action, app.slug()])
        .stdin(input)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .ctx(|| "could not start pkexec".into())?;
    match output.status.code() {
        Some(0) => Ok(()),
        // 126: prompt dismissed. 127: not authorized, or no prompt available.
        Some(126 | 127) => Err(Error::NotAuthorized),
        _ => {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(Error::Helper(if message.is_empty() {
                "the install helper stopped unexpectedly".into()
            } else {
                message
            }))
        }
    }
}

fn cache_dir() -> Result<PathBuf> {
    if is_root() {
        return Ok("/var/cache/gravity-launcher".into());
    }
    let absolute = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    absolute("XDG_CACHE_HOME")
        .or_else(|| absolute("HOME").map(|h| h.join(".cache")))
        .map(|p| p.join("gravity-launcher"))
        .ok_or_else(|| Error::Helper("HOME is not set, so there is no place for the download".into()))
}

fn matches(path: &Path, digest: &Digest) -> bool {
    let Ok(mut file) = File::open(path) else { return false };
    let mut hasher = digest.hasher();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return hasher.finish() == *digest,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
}
