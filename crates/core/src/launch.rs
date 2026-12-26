use crate::{
    app::App,
    error::{Error, IoContext, Result},
    store::Store,
};
use std::{
    os::unix::process::CommandExt,
    process::{Command, Stdio},
};

/// Terminal emulators and the arguments that make them run a command, in order
/// of preference. The first is the freedesktop way to respect the user's choice.
const TERMINALS: [(&str, &[&str]); 6] = [
    ("xdg-terminal-exec", &[]),
    ("ptyxis", &["--new-window", "--"]),
    ("kgx", &["--"]),
    ("gnome-terminal", &["--"]),
    ("konsole", &["-e"]),
    ("xterm", &["-e"]),
];

/// Starts an app independently of this process.
pub fn launch(app: App) -> Result<()> {
    let store = Store::system();
    if store.installed(app).is_none() {
        return Err(Error::NotInstalled(app.name()));
    }
    let program = store.command_path(app);
    if app != App::Cli {
        return spawn(Command::new(&program)).ctx(|| format!("could not start {}", app.name()));
    }
    for (terminal, args) in TERMINALS {
        let mut command = Command::new(terminal);
        command.args(args).arg(&program);
        if spawn(command).is_ok() {
            return Ok(());
        }
    }
    Err(Error::Helper(format!("no terminal program was found. Run {} in a terminal", app.command())))
}

fn spawn(mut command: Command) -> std::io::Result<()> {
    // A new process group keeps Ctrl+C in our terminal away from the app.
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let mut child = command.spawn()?;
    // Reap the child, otherwise it stays a zombie while the window is open.
    std::thread::spawn(move || child.wait());
    Ok(())
}
