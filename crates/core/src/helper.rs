//! Entry point of the privileged helper.
//!
//! Its whole interface is an action, one of three app names, and for installs
//! a file. It looks up the expected checksum itself, so a caller cannot make
//! root install anything Google did not publish.

use crate::{
    app::{App, Arch},
    error::{Error, IoContext, Result},
    feed,
    store::Store,
};
use rustix::fs::OFlags;
use std::{fs::File, os::unix::fs::OpenOptionsExt, path::Path};

pub fn run(args: &[String]) -> Result<()> {
    if !rustix::process::geteuid().is_root() {
        return Err(Error::Helper("this helper is started by Gravity Launcher and needs administrator rights".into()));
    }
    let parse = |s: &str| s.parse::<App>().map_err(Error::Helper);
    let store = Store::system();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["install", app, file] => install(&store, parse(app)?, Path::new(file)),
        ["uninstall", app] => store.uninstall(parse(app)?),
        ["rollback", app] => store.rollback(parse(app)?).map(drop),
        _ => Err(Error::Helper("usage: helper install APP FILE | uninstall APP | rollback APP".into())),
    }
}

pub fn install(store: &Store, app: App, file: &Path) -> Result<()> {
    let release = feed::latest(app, Arch::current()?)?;
    // NOFOLLOW and NONBLOCK: the path belongs to the user, who could make it a
    // link to a private file or a pipe that never ends.
    let mut package = File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(file)
        .ctx(|| "could not open the downloaded package".into())?;
    if !package.metadata().is_ok_and(|m| m.is_file()) {
        return Err(Error::Helper("the package is not a regular file".into()));
    }
    store.install(&release, &mut package)
}
