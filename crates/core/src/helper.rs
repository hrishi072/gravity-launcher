//! Entry point of the privileged helper.
//!
//! Its whole interface is an action, one of three app names, and for installs
//! the package on standard input. Taking an open file instead of a path means
//! root never opens anything on the caller's behalf. It looks up the expected checksum itself, so a caller cannot make
//! root install anything Google did not publish.

use crate::{
    app::{App, Arch},
    error::{Error, IoContext, Result},
    feed,
    store::Store,
};
use std::{fs::File, os::fd::AsFd};

pub fn run(args: &[String]) -> Result<()> {
    if !rustix::process::geteuid().is_root() {
        return Err(Error::Helper("this helper is started by Gravity Launcher and needs administrator rights".into()));
    }
    let parse = |s: &str| s.parse::<App>().map_err(Error::Helper);
    let store = Store::system();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["install", app] => {
            let app = parse(app)?;
            let input = std::io::stdin().as_fd().try_clone_to_owned().ctx(|| "could not read the package".into())?;
            install(&store, app, File::from(input))
        }
        ["uninstall", app] => store.uninstall(parse(app)?),
        ["rollback", app] => store.rollback(parse(app)?).map(drop),
        _ => Err(Error::Helper("usage: helper install APP < FILE | uninstall APP | rollback APP".into())),
    }
}

pub fn install(store: &Store, app: App, mut package: File) -> Result<()> {
    // A pipe could block forever.
    if !package.metadata().is_ok_and(|m| m.is_file()) {
        return Err(Error::Helper("the package is not a regular file".into()));
    }
    let release = feed::latest(app, Arch::current()?)?;
    store.install(&release, &mut package)
}
