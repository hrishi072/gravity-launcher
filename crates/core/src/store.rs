//! The installed state on disk. Everything that writes here runs as root.
//!
//! ```text
//! /opt/gravity-launcher/
//!   .lock
//!   .staging/                     work area, emptied at the start of each run
//!   antigravity/
//!     2.43.1-4643048328658944/    one folder per version
//!     current -> 2.43.1-46...     the only thing an update switches
//!     held                        present after a rollback
//! ```
//!
//! There is no database. The folders are the state, so the two cannot disagree.

use crate::{
    app::App,
    archive,
    error::{Error, IoContext, Result},
    net::MAX_PACKAGE_BYTES,
    release::{Release, ReleaseId},
};
use rustix::fs::{CWD, RenameFlags, renameat_with, syncfs};
use std::{
    fs::{self, File, Permissions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

/// Present in every text file we create outside /opt. A file without it is
/// someone else's and is never touched.
const MARKER: &str = "managed-by-gravity-launcher";

#[derive(Debug, Clone)]
pub struct Store {
    opt: PathBuf,
    bin: PathBuf,
    share: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub id: ReleaseId,
    /// The other version kept on disk, if any.
    pub other: Option<ReleaseId>,
    /// Set by a rollback. Unattended updates skip the app while it is set.
    pub held: bool,
}

impl Store {
    pub fn system() -> Self {
        Store::under(Path::new("/"))
    }

    /// `root` is "/" in every shipped binary. Tests pass a temporary folder.
    pub fn under(root: &Path) -> Self {
        Store {
            opt: root.join("opt/gravity-launcher"),
            bin: root.join("usr/local/bin"),
            share: root.join("usr/local/share"),
        }
    }

    pub fn command_path(&self, app: App) -> PathBuf {
        self.bin.join(app.command())
    }

    pub fn icon_path(&self, app: App) -> PathBuf {
        self.share.join(format!("icons/hicolor/512x512/apps/{}.png", icon_name(app)))
    }

    fn app_dir(&self, app: App) -> PathBuf {
        self.opt.join(app.slug())
    }

    pub fn installed(&self, app: App) -> Option<Installed> {
        let dir = self.app_dir(app);
        let id: ReleaseId = fs::read_link(dir.join("current")).ok()?.to_str()?.parse().ok()?;
        if !dir.join(id.to_string()).is_dir() {
            return None;
        }
        let other = self.versions(app).into_iter().find(|v| *v != id);
        Some(Installed { id, other, held: dir.join("held").exists() })
    }

    fn versions(&self, app: App) -> Vec<ReleaseId> {
        fs::read_dir(self.app_dir(app))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .collect()
    }

    /// Takes the lock and clears leftovers of an interrupted run.
    fn begin(&self) -> Result<Lock> {
        fs::create_dir_all(&self.opt).ctx(|| format!("could not create {}", self.opt.display()))?;
        set_mode(&self.opt, 0o755)?;
        // Only root may open it. A lock needs no more than read access, so a
        // readable file would let any user block installs.
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.opt.join(".lock"))
            .ctx(|| "could not create the lock file".into())?;
        lock.try_lock().map_err(|_| Error::Busy)?;
        let lock = Lock(lock);
        remove_dir(&self.staging())?;
        Ok(lock)
    }

    fn staging(&self) -> PathBuf {
        self.opt.join(".staging")
    }

    /// Installs `release` from `package`, a file the caller does not vouch
    /// for. It is copied to a root-owned folder first and the copy is checked,
    /// so changing the original during the install has no effect.
    pub fn install(&self, release: &Release, package: &mut File) -> Result<()> {
        let _lock = self.begin()?;
        let app = release.app;
        self.check_conflicts(app)?;
        // Checked here, not only when an update is offered, so an old answer
        // from the feed cannot bring back a version with known holes.
        if self.installed(app).is_some_and(|i| release.id.version < i.id.version) {
            return Err(Error::Downgrade(release.id.version_string()));
        }

        let staging = self.staging();
        fs::create_dir(&staging).ctx(|| format!("could not create {}", staging.display()))?;
        set_mode(&staging, 0o700)?;
        let result = self.install_staged(release, package, &staging);
        let cleaned = remove_dir(&staging);
        result.and(cleaned)
    }

    fn install_staged(&self, release: &Release, package: &mut File, staging: &Path) -> Result<()> {
        let app = release.app;
        let mut copy = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(staging.join("package"))
            .ctx(|| "could not copy the package".into())?;
        let mut hasher = release.digest.hasher();
        let mut buf = vec![0u8; 256 * 1024];
        let mut total = 0u64;
        loop {
            let n = package.read(&mut buf).ctx(|| "could not read the package".into())?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > MAX_PACKAGE_BYTES {
                return Err(Error::Archive("the package is larger than expected".into()));
            }
            hasher.update(&buf[..n]);
            copy.write_all(&buf[..n]).ctx(|| "could not copy the package".into())?;
        }
        if hasher.finish() != release.digest {
            return Err(Error::Checksum);
        }

        let tree = staging.join("tree");
        archive::unpack(&mut copy, release.format, &tree)?;
        find_executable(app, &tree)?;

        // The version to keep for a rollback: the active one, or on a
        // reinstall the one that was already kept.
        let keep = self.installed(app).and_then(|i| if i.id == release.id { i.other } else { Some(i.id) });
        let dir = self.app_dir(app);
        fs::create_dir_all(&dir).ctx(|| format!("could not create {}", dir.display()))?;
        set_mode(&dir, 0o755)?;
        let target = dir.join(release.id.to_string());
        // The files must be on disk before anything points to them, or a power
        // cut could leave `current` on a folder of empty files.
        File::open(&tree).and_then(|f| Ok(syncfs(f)?)).ctx(|| "could not write to disk".into())?;
        // On a reinstall the two copies trade places in one step, so there is
        // no moment without a complete one. The old copy goes with `staging`.
        let flags = if target.exists() { RenameFlags::EXCHANGE } else { RenameFlags::NOREPLACE };
        renameat_with(CWD, &tree, CWD, &target, flags)
            .map_err(io::Error::from)
            .ctx(|| "could not move the new version into place".into())?;
        // Label files for systems where SELinux is enforcing. Harmless elsewhere.
        run_quietly("/usr/sbin/restorecon", &["-RF".as_ref(), target.as_os_str()]);

        self.activate(app, release.id)?;
        self.set_held(app, false)?;

        for old in self.versions(app) {
            if old != release.id && Some(old) != keep {
                remove_dir(&dir.join(old.to_string()))?;
            }
        }
        Ok(())
    }

    /// Switches to the other installed version and holds it there.
    pub fn rollback(&self, app: App) -> Result<ReleaseId> {
        let _lock = self.begin()?;
        let now = self.installed(app).ok_or(Error::NotInstalled(app.name()))?;
        let other = now.other.ok_or(Error::NoPrevious(app.name()))?;
        self.check_conflicts(app)?;
        // Hold first: if we crash in between, the worst case is a skipped
        // automatic update, not an undone rollback.
        self.set_held(app, true)?;
        self.activate(app, other)?;
        Ok(other)
    }

    /// Removes the app. User settings in home folders are left alone.
    pub fn uninstall(&self, app: App) -> Result<()> {
        let _lock = self.begin()?;
        let dir = self.app_dir(app);
        if !dir.exists() {
            return Err(Error::NotInstalled(app.name()));
        }
        for path in self.integration_paths(app) {
            if self.is_ours(app, &path) {
                fs::remove_file(&path).ctx(|| format!("could not remove {}", path.display()))?;
            }
        }
        self.refresh_menus();
        remove_dir(&dir)
    }

    fn set_held(&self, app: App, held: bool) -> Result<()> {
        let path = self.app_dir(app).join("held");
        let result = if held { fs::write(&path, "") } else { fs::remove_file(&path) };
        match result {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                Err(e).ctx(|| format!("could not update {}", path.display()))
            }
            _ => Ok(()),
        }
    }

    /// Makes `id` the active version. If that fails halfway, the version that
    /// was active before is restored, so an error means nothing changed.
    fn activate(&self, app: App, id: ReleaseId) -> Result<()> {
        let before = self.installed(app).map(|i| i.id);
        let result = self.switch(app, id);
        if result.is_err() {
            match before {
                Some(before) => drop(self.switch(app, before)),
                None => drop(fs::remove_file(self.app_dir(app).join("current"))),
            }
        }
        result
    }

    /// Points `current` at `id`, then refreshes the command, menu entry and icon.
    fn switch(&self, app: App, id: ReleaseId) -> Result<()> {
        let dir = self.app_dir(app);
        let version_dir = dir.join(id.to_string());
        let executable = find_executable(app, &version_dir)?;
        replace_link(Path::new(&id.to_string()), &dir.join("current"))?;

        let program = dir.join("current").join(executable);
        let command = self.command_path(app);
        create_parent(&command)?;
        match app {
            // The CLI replaces its own binary in the background. That cannot
            // work in a root-owned folder, so it is told not to try.
            App::Cli => write_file(
                &command,
                format!(
                    "#!/bin/sh\n# {MARKER}\nexport AGY_CLI_DISABLE_AUTO_UPDATE=true\nexec '{}' \"$@\"\n",
                    program.display()
                ),
                0o755,
            )?,
            App::Desktop | App::Ide => replace_link(&program, &command)?,
        }

        if let Some(entry) = desktop_entry(app, &command) {
            let path = self.desktop_file(app);
            create_parent(&path)?;
            write_file(&path, &entry, 0o644)?;
        }
        if let Some(source) = icon_source(app, &version_dir) {
            let icon = self.icon_path(app);
            create_parent(&icon)?;
            let bytes = fs::read(&source).ctx(|| format!("could not read {}", source.display()))?;
            write_file(&icon, bytes, 0o644)?;
        }
        self.refresh_menus();
        Ok(())
    }

    fn refresh_menus(&self) {
        run_quietly("/usr/bin/update-desktop-database", &["-q".as_ref(), self.share.join("applications").as_os_str()]);
        // GNOME looks for new icons only when the time of the theme folder
        // changes. A new file deeper inside does not change it, so the icon of
        // the second app would stay missing until the next login.
        if let Ok(theme) = File::open(self.share.join("icons/hicolor")) {
            let _ = theme.set_modified(SystemTime::now());
        }
    }

    /// File names match the app ids the programs report to the desktop. If they
    /// differ, GNOME shows a generic icon and sign-in links do not return.
    fn desktop_file(&self, app: App) -> PathBuf {
        let name = if app == App::Desktop { "antigravity-app" } else { app.slug() };
        self.share.join(format!("applications/{name}.desktop"))
    }

    fn integration_paths(&self, app: App) -> Vec<PathBuf> {
        let mut paths = vec![self.command_path(app)];
        if app != App::Cli {
            paths.extend([self.desktop_file(app), self.icon_path(app)]);
        }
        paths
    }

    fn check_conflicts(&self, app: App) -> Result<()> {
        match self.conflicts(app).into_iter().next() {
            Some(path) => Err(Error::Conflict(path)),
            None => Ok(()),
        }
    }

    /// Files another installer put where ours would go.
    pub fn conflicts(&self, app: App) -> Vec<PathBuf> {
        let mut paths = self.integration_paths(app);
        paths.retain(|p| p.symlink_metadata().is_ok() && !self.is_ours(app, p));
        paths
    }

    fn is_ours(&self, app: App, path: &Path) -> bool {
        if path == self.icon_path(app) {
            return true; // The name itself carries our prefix.
        }
        if let Ok(target) = fs::read_link(path) {
            return target.starts_with(self.app_dir(app));
        }
        let mut head = Vec::new();
        File::open(path)
            .and_then(|f| f.take(4096).read_to_end(&mut head))
            .is_ok_and(|_| String::from_utf8_lossy(&head).contains(MARKER))
    }
}

/// Held while the store changes. The kernel also releases it if we crash.
struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // WHY not just close the file: a child process that is being started at
        // this moment has a copy of it, and the lock lives until the last copy
        // is closed. Unlocking releases it for every copy. See BUG-001.
        let _ = self.0.unlock();
    }
}

fn find_executable(app: App, tree: &Path) -> Result<&'static str> {
    app.executables().iter().copied().find(|e| tree.join(e).is_file()).ok_or_else(|| {
        Error::Archive(format!("{} was not found inside. Google may have changed the package layout", app.name()))
    })
}

fn icon_name(app: App) -> String {
    format!("gravity-launcher-{}", app.slug())
}

fn icon_source(app: App, version_dir: &Path) -> Option<PathBuf> {
    let relative = match app {
        App::Desktop => "usr/share/icons/hicolor/512x512/apps/antigravity-app.png",
        App::Ide => "resources/app/resources/linux/code.png",
        App::Cli => return None,
    };
    // An app without an icon still works, so a missing file is not an error.
    Some(version_dir.join(relative)).filter(|p| p.is_file())
}

fn desktop_entry(app: App, command: &Path) -> Option<String> {
    let (class, mime, categories, new_window) = match app {
        App::Desktop => ("antigravity-app", "x-scheme-handler/antigravity;", "Development;", false),
        App::Ide => (
            "antigravity-ide",
            "x-scheme-handler/antigravity-ide;text/plain;inode/directory;",
            "Development;IDE;TextEditor;",
            true,
        ),
        App::Cli => return None,
    };
    let (name, comment, icon, exec) = (app.name(), app.summary(), icon_name(app), command.display());
    let mut entry = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec={exec} %U\nIcon={icon}\n\
         Terminal=false\nStartupNotify=true\nStartupWMClass={class}\nCategories={categories}\nMimeType={mime}\n\
         X-Origin={MARKER}\n"
    );
    if new_window {
        entry.push_str(&format!(
            "Actions=new-window;\n\n[Desktop Action new-window]\nName=New Window\nExec={exec} --new-window %U\nIcon={icon}\n"
        ));
    }
    Some(entry)
}

fn create_parent(path: &Path) -> Result<()> {
    let Some(parent) = path.parent() else { return Ok(()) };
    fs::create_dir_all(parent).ctx(|| format!("could not create {}", parent.display()))
}

/// Writes next to the target and renames, so readers never see half a file.
fn write_file(path: &Path, content: impl AsRef<[u8]>, mode: u32) -> Result<()> {
    let temp = temp_name(path);
    let _ = fs::remove_file(&temp);
    let result = fs::write(&temp, content)
        .and_then(|()| fs::set_permissions(&temp, Permissions::from_mode(mode)))
        .and_then(|()| fs::rename(&temp, path));
    result.ctx(|| format!("could not write {}", path.display()))
}

fn replace_link(target: &Path, link: &Path) -> Result<()> {
    let temp = temp_name(link);
    let _ = fs::remove_file(&temp);
    symlink(target, &temp).and_then(|()| fs::rename(&temp, link)).ctx(|| format!("could not write {}", link.display()))
}

fn temp_name(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.gravity-launcher-new"))
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    fs::set_permissions(path, Permissions::from_mode(mode))
        .ctx(|| format!("could not set permissions on {}", path.display()))
}

fn remove_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e).ctx(|| format!("could not remove {}", path.display())),
        _ => Ok(()),
    }
}

/// For optional system tools. Their absence or failure must not fail an install.
fn run_quietly(program: &str, args: &[&std::ffi::OsStr]) {
    let _ = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
