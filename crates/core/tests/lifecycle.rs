//! Drives the store the way the helper does, against a temporary root folder.

#![allow(clippy::unwrap_used)]

use flate2::{Compression, write::GzEncoder};
use gravity_core::{App, Error, Release, digest::Digest, release::Format, store::Store};
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    store: Store,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let store = Store::under(root.path());
        Fixture { root, store }
    }

    fn path(&self, p: &str) -> PathBuf {
        self.root.path().join(p)
    }

    fn install(&self, app: App, id: &str, tar: Vec<u8>) -> Result<(), Error> {
        let (release, mut package) = package(app, id, tar);
        self.store.install(&release, &mut package)
    }

    fn installed_id(&self, app: App) -> Option<String> {
        self.store.installed(app).map(|i| i.id.to_string())
    }
}

/// Wraps tar bytes into a package with a matching release record.
fn package(app: App, id: &str, tar: Vec<u8>) -> (Release, File) {
    let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
    gz.write_all(&tar).unwrap();
    let bytes = gz.finish().unwrap();
    let mut hasher = Digest::Sha256([0; 32]).hasher();
    hasher.update(&bytes);
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(&bytes).unwrap();
    std::io::Seek::rewind(&mut file).unwrap();
    let format = if app == App::Cli { Format::TarGzFlat } else { Format::TarGzFolder };
    (Release { app, id: id.parse().unwrap(), url: String::new(), digest: hasher.finish(), format }, file)
}

/// Writes the name straight into the header, because the tar crate refuses to
/// create the malicious names we need.
fn entry(tar: &mut tar::Builder<Vec<u8>>, name: &str, mode: u32, body: &str) {
    let mut h = tar::Header::new_gnu();
    h.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
    h.set_mode(mode);
    h.set_size(body.len() as u64);
    h.set_cksum();
    tar.append(&h, body.as_bytes()).unwrap();
}

fn link(tar: &mut tar::Builder<Vec<u8>>, name: &str, target: &str) {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(tar::EntryType::Symlink);
    h.set_size(0);
    h.set_mode(0o777);
    tar.append_link(&mut h, name, target).unwrap();
}

fn cli_tar(says: &str) -> Vec<u8> {
    let mut t = tar::Builder::new(Vec::new());
    entry(&mut t, "antigravity", 0o755, &format!("#!/bin/sh\necho {says} \"$@\"\n"));
    t.into_inner().unwrap()
}

fn ide_tar() -> tar::Builder<Vec<u8>> {
    let mut t = tar::Builder::new(Vec::new());
    entry(&mut t, "Antigravity IDE/bin/antigravity-ide", 0o755, "#!/bin/sh\necho ide\n");
    entry(&mut t, "Antigravity IDE/resources/app/resources/linux/code.png", 0o644, "png");
    entry(&mut t, "Antigravity IDE/chrome-sandbox", 0o4755, "x");
    link(&mut t, "Antigravity IDE/lib.so", "chrome-sandbox");
    t
}

fn run(path: &Path) -> String {
    String::from_utf8(Command::new(path).arg("hi").output().unwrap().stdout).unwrap()
}

#[test]
fn update_rollback_and_uninstall() {
    let f = Fixture::new();
    let agy = f.path("usr/local/bin/agy");

    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();
    assert_eq!(run(&agy), "one hi\n");
    assert_eq!(f.store.installed(App::Cli).unwrap().other, None);

    f.install(App::Cli, "1.1.0-2", cli_tar("two")).unwrap();
    assert_eq!(run(&agy), "two hi\n");

    f.store.rollback(App::Cli).unwrap();
    assert_eq!(run(&agy), "one hi\n");
    assert!(f.store.installed(App::Cli).unwrap().held, "a rollback must stop unattended updates");

    f.install(App::Cli, "1.2.0-3", cli_tar("three")).unwrap();
    let now = f.store.installed(App::Cli).unwrap();
    assert_eq!((now.id.to_string(), now.other.unwrap().to_string()), ("1.2.0-3".into(), "1.0.0-1".into()));
    assert!(!now.held);
    assert!(!f.path("opt/gravity-launcher/antigravity-cli/1.1.0-2").exists(), "only two versions are kept");

    f.store.uninstall(App::Cli).unwrap();
    assert!(!agy.exists() && !f.path("opt/gravity-launcher/antigravity-cli").exists());
    assert!(matches!(f.store.uninstall(App::Cli), Err(Error::NotInstalled(_))));
}

#[test]
fn ide_gets_a_command_menu_entry_and_icon_without_setuid() {
    let f = Fixture::new();
    f.install(App::Ide, "2.10.0-5", ide_tar().into_inner().unwrap()).unwrap();

    assert_eq!(run(&f.path("usr/local/bin/antigravity-ide")), "ide\n");
    let entry = fs::read_to_string(f.path("usr/local/share/applications/antigravity-ide.desktop")).unwrap();
    assert!(entry.contains("x-scheme-handler/antigravity-ide"));
    assert!(!entry.contains("no-sandbox"));
    assert!(f.store.icon_path(App::Ide).exists());
    let dir = f.path("opt/gravity-launcher/antigravity-ide/current");
    assert_eq!(fs::metadata(dir.join("chrome-sandbox")).unwrap().permissions().mode() & 0o7777, 0o755);
    assert_eq!(fs::read_link(dir.join("lib.so")).unwrap(), Path::new("chrome-sandbox"));
}

#[test]
fn a_changed_package_is_refused_and_the_old_version_keeps_working() {
    let f = Fixture::new();
    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();

    let (release, _) = package(App::Cli, "1.1.0-2", cli_tar("two"));
    let (_, mut evil) = package(App::Cli, "1.1.0-2", cli_tar("evil"));
    assert!(matches!(f.store.install(&release, &mut evil), Err(Error::Checksum)));

    assert_eq!(run(&f.path("usr/local/bin/agy")), "one hi\n");
    assert!(!f.path("opt/gravity-launcher/.staging").exists());
}

#[test]
fn hostile_archives_cannot_write_outside_their_folder() {
    type Build = fn(&mut tar::Builder<Vec<u8>>);
    let cases: [(&str, Build); 7] = [
        ("parent path", |t| entry(t, "../../../../escaped", 0o644, "x")),
        ("absolute path", |t| entry(t, "/tmp/gravity-launcher-escaped", 0o644, "x")),
        ("absolute link", |t| link(t, "l", "/etc/passwd")),
        ("climbing link", |t| link(t, "a/l", "../../x")),
        ("write through link", |t| {
            link(t, "d", "sub");
            entry(t, "d/file", 0o644, "x");
        }),
        ("climb hidden behind another link", |t| {
            link(t, "a/b/c/s", "../../..");
            link(t, "out", "a/b/c/s/../../etc");
        }),
        ("link placed through a link", |t| {
            link(t, "d", "a/b");
            link(t, "d/job", "x");
        }),
    ];
    for (name, build) in cases {
        let f = Fixture::new();
        let mut t = tar::Builder::new(Vec::new());
        entry(&mut t, "antigravity", 0o755, "x");
        build(&mut t);
        let result = f.install(App::Cli, "1.0.0-1", t.into_inner().unwrap());
        assert!(result.is_err(), "{name} was accepted");
        assert_eq!(f.installed_id(App::Cli), None, "{name} left something installed");
        assert!(!f.path("escaped").exists() && !f.path("usr/local/bin/agy").exists());
    }
    assert!(!Path::new("/tmp/gravity-launcher-escaped").exists());
}

#[test]
fn files_from_other_installers_are_never_touched() {
    let f = Fixture::new();
    let command = f.path("usr/local/bin/agy");
    fs::create_dir_all(command.parent().unwrap()).unwrap();
    symlink("/opt/other/agy", &command).unwrap();

    assert!(matches!(f.install(App::Cli, "1.0.0-1", cli_tar("one")), Err(Error::Conflict(p)) if p == command));
    assert_eq!(fs::read_link(&command).unwrap(), Path::new("/opt/other/agy"));

    // The same holds on removal, if someone replaced our command later.
    fs::remove_file(&command).unwrap();
    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();
    fs::remove_file(&command).unwrap();
    fs::write(&command, "mine").unwrap();
    f.store.uninstall(App::Cli).unwrap();
    assert_eq!(fs::read_to_string(&command).unwrap(), "mine");
}

#[test]
fn a_package_without_the_program_does_not_replace_a_working_one() {
    let f = Fixture::new();
    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();
    let mut t = tar::Builder::new(Vec::new());
    entry(&mut t, "renamed-by-google", 0o755, "x");
    assert!(matches!(f.install(App::Cli, "1.1.0-2", t.into_inner().unwrap()), Err(Error::Archive(_))));
    assert_eq!(run(&f.path("usr/local/bin/agy")), "one hi\n");
}

#[test]
fn recovers_from_an_interrupted_run_and_reinstalls_in_place() {
    let f = Fixture::new();
    fs::create_dir_all(f.path("opt/gravity-launcher/.staging/tree/half")).unwrap();
    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();
    f.install(App::Cli, "1.0.0-1", cli_tar("fixed")).unwrap();
    assert_eq!(run(&f.path("usr/local/bin/agy")), "fixed hi\n");
}

#[test]
fn only_one_install_runs_at_a_time() {
    let f = Fixture::new();
    fs::create_dir_all(f.path("opt/gravity-launcher")).unwrap();
    let lock = File::create(f.path("opt/gravity-launcher/.lock")).unwrap();
    lock.lock().unwrap();
    assert!(matches!(f.install(App::Cli, "1.0.0-1", cli_tar("one")), Err(Error::Busy)));
}

#[test]
fn a_reinstall_keeps_the_version_to_go_back_to() {
    let f = Fixture::new();
    f.install(App::Cli, "1.0.0-1", cli_tar("one")).unwrap();
    f.install(App::Cli, "1.1.0-2", cli_tar("two")).unwrap();
    f.install(App::Cli, "1.1.0-2", cli_tar("two again")).unwrap();
    f.store.rollback(App::Cli).unwrap();
    assert_eq!(run(&f.path("usr/local/bin/agy")), "one hi\n");
}

#[test]
fn an_older_release_is_refused() {
    let f = Fixture::new();
    f.install(App::Cli, "1.1.0-2", cli_tar("new")).unwrap();
    assert!(matches!(f.install(App::Cli, "1.0.0-1", cli_tar("old")), Err(Error::Downgrade(_))));
    assert_eq!(run(&f.path("usr/local/bin/agy")), "new hi\n");
}

#[test]
fn a_failure_while_switching_restores_the_earlier_version() {
    let f = Fixture::new();
    f.install(App::Ide, "1.0.0-1", ide_tar().into_inner().unwrap()).unwrap();
    // A file where the menu folder should be makes the last steps fail.
    let menu = f.path("usr/local/share/applications");
    fs::remove_dir_all(&menu).unwrap();
    fs::write(&menu, "").unwrap();
    assert!(f.install(App::Ide, "2.0.0-2", ide_tar().into_inner().unwrap()).is_err());
    assert_eq!(f.installed_id(App::Ide).as_deref(), Some("1.0.0-1"));
    assert_eq!(run(&f.path("usr/local/bin/antigravity-ide")), "ide\n");
}

#[test]
fn desktops_are_told_about_icon_changes() {
    let f = Fixture::new();
    let install = |id| f.install(App::Ide, id, ide_tar().into_inner().unwrap()).unwrap();
    install("1.0.0-1");
    // GNOME looks for new icons only when the time of this folder changes, and
    // a file deeper inside does not change it.
    let theme = f.path("usr/local/share/icons/hicolor");
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
    let make_old = || fs::File::open(&theme).unwrap().set_modified(old).unwrap();
    let modified = || fs::metadata(&theme).unwrap().modified().unwrap();

    make_old();
    install("2.0.0-2");
    assert!(modified() > old, "after an install");
    make_old();
    f.store.uninstall(App::Ide).unwrap();
    assert!(modified() > old, "after a removal");
}
