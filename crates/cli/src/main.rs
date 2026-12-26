use clap::{Parser, Subcommand};
use gravity_core::{App, Error, Result, doctor, launch, ops, ops::Progress, store::Store};
use std::{
    cell::Cell,
    io::{IsTerminal, Write},
    process::ExitCode,
    sync::atomic::AtomicBool,
};

/// Install and update Google Antigravity apps on Linux.
///
/// Unofficial. Not affiliated with or endorsed by Google.
/// APP is one of: desktop, ide, cli.
#[derive(Parser)]
#[command(name = "gravity-launcher", version, arg_required_else_help = true)]
struct Args {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show installed and available versions
    Status {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
        /// Do not contact Google; show installed versions only
        #[arg(long)]
        offline: bool,
    },
    /// Install apps, or reinstall them to repair a broken copy
    Install {
        #[arg(required = true, value_name = "APP")]
        apps: Vec<App>,
    },
    /// Update the given apps, or every installed app
    Update {
        #[arg(value_name = "APP")]
        apps: Vec<App>,
        /// Skip apps that were rolled back (used by the update timer)
        #[arg(long)]
        unattended: bool,
    },
    /// Switch an app back to the version it had before
    Rollback {
        #[arg(value_name = "APP")]
        app: App,
    },
    /// Remove apps. Your settings and projects are kept
    Uninstall {
        #[arg(required = true, value_name = "APP")]
        apps: Vec<App>,
    },
    /// Start an app
    Launch {
        #[arg(value_name = "APP")]
        app: App,
    },
    /// Look for problems that stop the apps from working
    Doctor,
}

fn main() -> ExitCode {
    let ok = match Args::parse().command {
        Cmd::Status { json, offline } => status(json, offline),
        Cmd::Install { apps } => each(&apps, install),
        Cmd::Update { apps, unattended } => update(&apps, unattended),
        Cmd::Rollback { app } => each(&[app], |app| {
            ops::rollback(app)?;
            let id = Store::system().installed(app).map(|i| i.id.version_string()).unwrap_or_default();
            println!(
                "{} is back on {id}. Automatic updates skip it until you run: gravity-launcher update {app}",
                app.name()
            );
            Ok(())
        }),
        Cmd::Uninstall { apps } => each(&apps, |app| {
            ops::uninstall(app)?;
            println!("Removed {}. Your settings were kept.", app.name());
            Ok(())
        }),
        Cmd::Launch { app } => each(&[app], launch::launch),
        Cmd::Doctor => {
            let checks = doctor::run();
            for c in &checks {
                println!("{}  {}", if c.ok { "ok     " } else { "problem" }, c.message);
            }
            checks.iter().all(|c| c.ok)
        }
    };
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Runs `action` for every app. One failure does not stop the others.
fn each(apps: &[App], action: impl Fn(App) -> Result<()>) -> bool {
    let mut ok = true;
    for &app in apps {
        if let Err(e) = action(app) {
            let message = e.to_string();
            let prefix = if message.starts_with(app.name()) { String::new() } else { format!("{}: ", app.name()) };
            eprintln!("{prefix}{message}");
            ok = false;
        }
    }
    ok
}

fn update(apps: &[App], unattended: bool) -> bool {
    let store = Store::system();
    let apps = if apps.is_empty() {
        App::ALL.into_iter().filter(|a| store.installed(*a).is_some()).collect()
    } else {
        apps.to_vec()
    };
    if apps.is_empty() {
        println!("No Antigravity app is installed. Try: gravity-launcher install desktop");
        return true;
    }
    each(&apps, |app| {
        let installed = store.installed(app).ok_or(Error::NotInstalled(app.name()))?;
        if unattended && installed.held {
            println!("{} is held at {} after a rollback.", app.name(), installed.id.version_string());
            return Ok(());
        }
        if ops::latest(app)?.id.supersedes(&installed.id) {
            return install(app);
        }
        println!("{} {} is up to date.", app.name(), installed.id.version_string());
        Ok(())
    })
}

fn install(app: App) -> Result<()> {
    let live = std::io::stderr().is_terminal();
    let shown = Cell::new(None);
    let progress = |p: Progress| match p {
        Progress::Checking => {}
        Progress::Downloading { done, total: Some(total) } if live && total > 0 => {
            let percent = done * 100 / total;
            if shown.replace(Some(percent)) != Some(percent) {
                eprint!("\rDownloading {} {percent:>3}% of {} MB", app.name(), total / 1_000_000);
                let _ = std::io::stderr().flush();
            }
        }
        Progress::Downloading { .. } => {}
        Progress::Installing => {
            if shown.get().is_some() {
                eprintln!();
            }
            eprintln!("Verifying and installing {}", app.name());
        }
    };
    // Ctrl+C ends the process; the next run cleans up, so no cancel flag is needed.
    let result = ops::install(app, &progress, &AtomicBool::new(false));
    if result.is_err() && live && shown.get().is_some_and(|p| p < 100) {
        eprintln!();
    }
    let release = result?;
    println!("{} {} is installed. Start it with: {}", app.name(), release.id.version_string(), app.command());
    Ok(())
}

fn status(json: bool, offline: bool) -> bool {
    let store = Store::system();
    let latest: Vec<_> = std::thread::scope(|s| {
        let jobs = App::ALL.map(|app| s.spawn(move || (!offline).then(|| ops::latest(app))));
        jobs.into_iter().map(|j| j.join().unwrap_or(None)).collect()
    });

    let mut rows = Vec::new();
    let mut ok = true;
    for (app, latest) in App::ALL.into_iter().zip(latest) {
        let installed = store.installed(app);
        let (latest, error) = match latest {
            Some(Ok(r)) => (Some(r.id), None),
            Some(Err(e)) => (None, Some(e.to_string())),
            None => (None, None),
        };
        ok &= error.is_none();
        let update = matches!((&installed, latest), (Some(i), Some(l)) if l.supersedes(&i.id));
        if json {
            rows.push(serde_json::json!({
                "app": app.slug(),
                "installed": installed.as_ref().map(|i| i.id.to_string()),
                "latest": latest.map(|l| l.to_string()),
                "update_available": update,
                "held": installed.as_ref().is_some_and(|i| i.held),
                "error": error,
            }));
            continue;
        }
        let version = installed.as_ref().map_or("not installed".into(), |i| i.id.version_string());
        let note = match (&installed, latest, &error) {
            (_, _, Some(e)) => e.clone(),
            (Some(i), Some(l), _) if update && i.held => {
                format!("{} available, held after rollback", l.version_string())
            }
            (_, Some(l), _) if update => format!("{} available", l.version_string()),
            (Some(_), Some(_), _) => "up to date".into(),
            (None, Some(l), _) => format!("{} available", l.version_string()),
            _ => String::new(),
        };
        println!("{}", format!("{:<16} {version:<14} {note}", app.name()).trim_end());
    }
    if json {
        println!("{:#}", serde_json::Value::Array(rows));
    }
    ok
}
