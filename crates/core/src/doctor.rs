//! Checks for problems that would otherwise show up as an app that does not start.

use crate::{app::App, store::Store};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug)]
pub struct Check {
    pub ok: bool,
    pub message: String,
}

pub fn run() -> Vec<Check> {
    let store = Store::system();
    let mut checks = vec![user_namespaces(), command_folder()];
    for app in App::ALL {
        for path in store.conflicts(app) {
            checks.push(Check {
                ok: false,
                message: format!("{} belongs to another installer and blocks {}", path.display(), app.name()),
            });
        }
        if store.installed(app).is_none() {
            continue;
        }
        let command = store.command_path(app);
        if let Some(first) = find_in_path(app.command()).filter(|p| *p != command) {
            checks.push(Check {
                ok: false,
                message: format!(
                    "typing \"{}\" runs {} instead of the version installed here",
                    app.command(),
                    first.display()
                ),
            });
        }
        checks.push(libraries(app, &store));
    }
    checks
}

fn user_namespaces() -> Check {
    let zero = |p: &str| fs::read_to_string(p).is_ok_and(|v| v.trim() == "0");
    let on = |p: &str| fs::read_to_string(p).is_ok_and(|v| v.trim() == "1");
    let blocked = zero("/proc/sys/user/max_user_namespaces")
        || zero("/proc/sys/kernel/unprivileged_userns_clone")
        || on("/proc/sys/kernel/apparmor_restrict_unprivileged_userns");
    Check {
        ok: !blocked,
        message: if blocked {
            "user namespaces are restricted, so the Antigravity sandbox cannot start".into()
        } else {
            "the app sandbox is available".into()
        },
    }
}

fn command_folder() -> Check {
    let ok = env::var_os("PATH").is_some_and(|p| env::split_paths(&p).any(|d| d == Path::new("/usr/local/bin")));
    Check { ok, message: format!("/usr/local/bin is {}in PATH", if ok { "" } else { "not " }) }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}

fn libraries(app: App, store: &Store) -> Check {
    // The IDE command is a script; the program that needs libraries is its
    // neighbour one folder up.
    let program = match app {
        App::Ide => fs::canonicalize(store.command_path(app))
            .ok()
            .and_then(|p| Some(p.parent()?.parent()?.join("antigravity-ide"))),
        App::Desktop => fs::canonicalize(store.command_path(app)).ok(),
        App::Cli => None,
    };
    let Some(program) = program else {
        return Check { ok: true, message: format!("{} is installed", app.name()) };
    };
    let output = Command::new("ldd").arg(program).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let missing: Vec<String> = output
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("not found"))
        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
        .collect();
    Check {
        ok: missing.is_empty(),
        message: if missing.is_empty() {
            format!("{} has every library it needs", app.name())
        } else {
            format!("{} needs missing libraries: {}", app.name(), missing.join(", "))
        },
    }
}
