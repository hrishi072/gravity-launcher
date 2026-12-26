//! The desktop window. It only shows state and forwards clicks; every action
//! is a call into `gravity_core::ops`, the same one the CLI makes.

mod window;
mod worker;

use adw::prelude::*;
use gtk::glib;

pub const APP_ID: &str = "io.github.hrishi072.GravityLauncher";

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(|app| match app.active_window() {
        // A second start brings the open window forward.
        Some(window) => window.present(),
        None => window::build(app).present(),
    });
    app.run()
}
