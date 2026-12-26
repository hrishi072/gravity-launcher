//! Background work. Installs run one at a time on a single thread, because
//! the helper allows only one anyway and a queue is clearer than an error.

use async_channel::Sender;
use gravity_core::{
    App, Release, Result, doctor,
    ops::{self, Progress},
};
use std::{
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Rollback,
    Uninstall,
}

pub struct Job {
    pub app: App,
    pub action: Action,
    pub cancel: Arc<AtomicBool>,
}

pub enum Event {
    Latest(App, Result<Release>),
    Progress(App, Progress),
    Finished(App, Action, Result<()>),
    Doctor(Vec<doctor::Check>),
}

/// Starts the queue. It ends when the returned sender is dropped.
pub fn start(events: Sender<Event>) -> mpsc::Sender<Job> {
    let (jobs, queue) = mpsc::channel::<Job>();
    thread::spawn(move || {
        for Job { app, action, cancel } in queue {
            let report = |p| drop(events.send_blocking(Event::Progress(app, p)));
            let result = match action {
                Action::Install => ops::install(app, &throttled(&report), &cancel).map(drop),
                Action::Rollback => ops::rollback(app),
                Action::Uninstall => ops::uninstall(app),
            };
            if events.send_blocking(Event::Finished(app, action, result)).is_err() {
                return;
            }
        }
    });
    jobs
}

/// Passes on at most one download update per percent. The download reports
/// every 256 KB, which would keep the window busy redrawing.
fn throttled(report: &dyn Fn(Progress)) -> impl Fn(Progress) + '_ {
    let last = std::cell::Cell::new(None);
    move |p| {
        let step = match p {
            Progress::Downloading { done, total } => {
                Some(total.filter(|t| *t > 0).map_or(done / 5_000_000, |t| done * 100 / t))
            }
            _ => None,
        };
        if step.is_none() || last.replace(step) != step {
            report(p);
        }
    }
}

pub fn check(app: App, events: Sender<Event>) {
    thread::spawn(move || drop(events.send_blocking(Event::Latest(app, ops::latest(app)))));
}

pub fn run_doctor(events: Sender<Event>) {
    thread::spawn(move || drop(events.send_blocking(Event::Doctor(doctor::run()))));
}
