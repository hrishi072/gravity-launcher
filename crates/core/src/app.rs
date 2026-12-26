use crate::error::{Error, Result};
use std::{fmt, str::FromStr};

/// The closed set of apps we manage. The helper parses its argument into this
/// type, so root can only ever act on these three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App {
    Desktop,
    Ide,
    Cli,
}

impl App {
    pub const ALL: [App; 3] = [App::Desktop, App::Ide, App::Cli];

    /// Used on the command line, in folder names and in file names.
    pub const fn slug(self) -> &'static str {
        match self {
            App::Desktop => "antigravity",
            App::Ide => "antigravity-ide",
            App::Cli => "antigravity-cli",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            App::Desktop => "Antigravity",
            App::Ide => "Antigravity IDE",
            App::Cli => "Antigravity CLI",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            App::Desktop => "Run and supervise coding agents",
            App::Ide => "Code editor with built-in agents",
            App::Cli => "Agents in your terminal",
        }
    }

    /// Command placed in /usr/local/bin.
    pub const fn command(self) -> &'static str {
        match self {
            App::Desktop => "antigravity",
            App::Ide => "antigravity-ide",
            App::Cli => "agy",
        }
    }

    /// Program inside the unpacked package. The desktop binary was called
    /// `antigravity` before 2.42.0, hence the list.
    pub const fn executables(self) -> &'static [&'static str] {
        match self {
            App::Desktop => &["antigravity-app", "antigravity"],
            App::Ide => &["bin/antigravity-ide"],
            App::Cli => &["antigravity", "agy"],
        }
    }
}

impl fmt::Display for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

impl FromStr for App {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, String> {
        match s {
            "antigravity" | "desktop" | "app" => Ok(App::Desktop),
            "antigravity-ide" | "ide" => Ok(App::Ide),
            "antigravity-cli" | "cli" | "agy" => Ok(App::Cli),
            _ => Err(format!("unknown app \"{s}\". Use desktop, ide or cli")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X64,
    Arm64,
}

impl Arch {
    pub fn current() -> Result<Self> {
        match std::env::consts::ARCH {
            "x86_64" => Ok(Arch::X64),
            "aarch64" => Ok(Arch::Arm64),
            other => Err(Error::UnsupportedArch(other)),
        }
    }
}
