use crate::{
    APP_ID,
    worker::{self, Action, Event, Job},
};
use adw::prelude::*;
use gravity_core::{
    App, Error, ReleaseId, doctor, launch,
    ops::Progress,
    store::{Installed, Store},
};
use gtk::{gio, glib};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const WEBSITE: &str = env!("CARGO_PKG_HOMEPAGE");
const ISSUES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");

/// What we know about the newest release of an app.
enum Latest {
    Checking,
    Known(ReleaseId),
    Failed(String),
}

enum Activity {
    Idle,
    Waiting,
    Running(Option<Progress>),
}

struct State {
    installed: Option<Installed>,
    latest: Latest,
    activity: Activity,
    cancel: Arc<AtomicBool>,
}

impl State {
    fn update(&self) -> Option<ReleaseId> {
        match (&self.installed, &self.latest) {
            (Some(i), Latest::Known(l)) if l.supersedes(&i.id) => Some(*l),
            _ => None,
        }
    }

    fn idle(&self) -> bool {
        matches!(self.activity, Activity::Idle)
    }
}

/// One app card. Widgets are created once; `render` sets them from `state`.
struct Card {
    app: App,
    state: RefCell<State>,
    icon: gtk::Image,
    status: gtk::Label,
    progress: gtk::ProgressBar,
    primary: gtk::Button,
    cancel: gtk::Button,
    menu: gtk::MenuButton,
}

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    update_all: gtk::Button,
    refresh: gtk::Button,
    cards: Vec<Card>,
    jobs: mpsc::Sender<Job>,
    events: async_channel::Sender<Event>,
}

pub fn build(app: &adw::Application) -> adw::ApplicationWindow {
    let (events, inbox) = async_channel::unbounded();
    let jobs = worker::start(events.clone());

    let refresh = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("Check for updates").build();
    let update_all =
        gtk::Button::builder().label("Update All").css_classes(["suggested-action"]).visible(false).build();
    let main_menu = gio::Menu::new();
    main_menu.append(Some("Check for _Problems"), Some("win.doctor"));
    main_menu.append(Some("_About Gravity Launcher"), Some("win.about"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Main menu")
        .primary(true)
        .menu_model(&main_menu)
        .build();
    let header = adw::HeaderBar::new();
    header.pack_start(&refresh);
    header.pack_end(&menu_button);
    header.pack_end(&update_all);

    let cards: Vec<Card> = App::ALL.into_iter().map(Card::new).collect();
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(12)
        .margin_bottom(24)
        .margin_start(12)
        .margin_end(12)
        .build();
    for card in &cards {
        list.append(&card.widget());
    }
    list.append(
        &gtk::Label::builder()
            .label("Unofficial. Apps are downloaded from Google and checked before they are installed.")
            .css_classes(["caption", "dim-label"])
            .wrap(true)
            .justify(gtk::Justification::Center)
            .margin_top(6)
            .build(),
    );

    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&adw::Clamp::builder().maximum_size(640).child(&list).build())
            .build(),
    ));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Gravity Launcher")
        .default_width(620)
        .default_height(500)
        .width_request(360)
        .height_request(300)
        .content(&view)
        .build();

    let ui = Rc::new(Ui { window: window.clone(), toasts, update_all, refresh, cards, jobs, events });
    ui.connect(app);
    ui.check_all();

    // The loop holds a weak reference, so closing the window frees everything.
    let weak = Rc::downgrade(&ui);
    glib::spawn_future_local(async move {
        while let Ok(event) = inbox.recv().await {
            let Some(ui) = weak.upgrade() else { return };
            ui.handle(event);
        }
    });
    // The window owns the state for as long as it is open.
    let owner = RefCell::new(Some(ui));
    window.connect_destroy(move |_| drop(owner.take()));
    window
}

impl Card {
    fn new(app: App) -> Self {
        let state = State {
            installed: Store::system().installed(app),
            latest: Latest::Checking,
            activity: Activity::Idle,
            cancel: Arc::default(),
        };
        Card {
            app,
            state: RefCell::new(state),
            icon: gtk::Image::builder().width_request(48).build(),
            status: gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["caption"]).build(),
            progress: gtk::ProgressBar::builder().visible(false).margin_top(6).build(),
            primary: gtk::Button::builder().valign(gtk::Align::Center).width_request(92).build(),
            cancel: gtk::Button::builder().label("Cancel").valign(gtk::Align::Center).width_request(92).build(),
            menu: gtk::MenuButton::builder()
                .icon_name("view-more-symbolic")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .tooltip_text(format!("More actions for {}", app.name()))
                .build(),
        }
    }

    fn widget(&self) -> gtk::Box {
        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();
        text.append(&gtk::Label::builder().label(self.app.name()).xalign(0.0).css_classes(["heading"]).build());
        text.append(
            &gtk::Label::builder().label(self.app.summary()).xalign(0.0).wrap(true).css_classes(["dim-label"]).build(),
        );
        text.append(&self.status);
        text.append(&self.progress);

        let row = gtk::Box::builder().spacing(12).css_classes(["card"]).build();
        for (child, start) in [(self.icon.upcast_ref::<gtk::Widget>(), 16), (text.upcast_ref(), 0)] {
            child.set_margin_start(start);
            child.set_margin_top(16);
            child.set_margin_bottom(16);
            row.append(child);
        }
        row.append(&self.primary);
        row.append(&self.cancel);
        self.menu.set_margin_end(12);
        row.append(&self.menu);
        row
    }

    fn render(&self) {
        let state = self.state.borrow();
        let installed = state.installed.as_ref();

        let icon_file = Store::system().icon_path(self.app);
        if installed.is_some() && icon_file.is_file() {
            self.icon.set_from_file(Some(icon_file));
            self.icon.set_pixel_size(48);
        } else {
            self.icon.set_icon_name(Some(match self.app {
                App::Desktop => "applications-science-symbolic",
                App::Ide => "text-editor-symbolic",
                App::Cli => "utilities-terminal-symbolic",
            }));
            self.icon.set_pixel_size(32);
        }

        let running = match &state.activity {
            Activity::Running(p) => p.as_ref(),
            _ => None,
        };
        let (status, fraction) = match (&state.activity, running) {
            (Activity::Waiting, _) => ("Waiting".to_owned(), None),
            (_, Some(Progress::Checking)) => ("Checking the latest version".to_owned(), None),
            (_, Some(Progress::Downloading { done, total: Some(total) })) if *total > 0 => (
                format!("Downloading {} of {} MB", done / 1_000_000, total / 1_000_000),
                Some(*done as f64 / *total as f64),
            ),
            (_, Some(Progress::Downloading { done, .. })) => (format!("Downloading, {} MB", done / 1_000_000), None),
            (_, Some(Progress::Installing)) => ("Verifying and installing".to_owned(), None),
            (Activity::Running(None), None) => ("Working".to_owned(), None),
            _ => (idle_status(&state), None),
        };
        self.status.set_label(&status);
        self.progress.set_visible(!state.idle());
        self.progress.set_fraction(fraction.unwrap_or(0.0));

        // Once the helper runs, stopping halfway is no longer offered.
        let can_cancel = matches!(state.activity, Activity::Waiting)
            || matches!(running, Some(Progress::Checking | Progress::Downloading { .. }));
        self.cancel.set_visible(!state.idle());
        self.cancel.set_sensitive(can_cancel && !state.cancel.load(Ordering::Relaxed));

        self.primary.set_visible(state.idle());
        let (label, suggested) = match (installed, state.update()) {
            (None, _) => ("Install", false),
            (Some(_), Some(_)) => ("Update", true),
            (Some(_), None) => ("Open", false),
        };
        self.primary.set_label(label);
        if suggested {
            self.primary.add_css_class("suggested-action");
        } else {
            self.primary.remove_css_class("suggested-action");
        }

        self.menu.set_sensitive(state.idle() && installed.is_some());
        let menu = gio::Menu::new();
        if let Some(installed) = installed {
            let slug = self.app.slug();
            let add = |label: &str, action: &str| {
                let item = gio::MenuItem::new(Some(label), None);
                item.set_action_and_target_value(Some(&format!("win.{action}")), Some(&slug.to_variant()));
                menu.append_item(&item);
            };
            if state.update().is_some() {
                add("_Open", "open");
            }
            if let Some(other) = installed.other {
                add(&format!("_Switch to {}", other.version_string()), "rollback");
            }
            add("_Reinstall", "reinstall");
            add("Re_move…", "uninstall");
        }
        self.menu.set_menu_model(Some(&menu));
    }
}

fn idle_status(state: &State) -> String {
    let version = state.installed.as_ref().map(|i| i.id.version_string());
    match (version, &state.latest) {
        (None, Latest::Checking) => "Not installed".into(),
        (None, Latest::Known(l)) => format!("Version {} available", l.version_string()),
        (Some(v), Latest::Checking) => format!("Version {v}, checking for updates"),
        (Some(v), Latest::Known(l)) => match state.update() {
            Some(_) if state.installed.as_ref().is_some_and(|i| i.held) => {
                format!("Version {v}, held after switching back. {} is available", l.version_string())
            }
            Some(_) => format!("Version {v}, update to {} available", l.version_string()),
            None => format!("Version {v}, up to date"),
        },
        (None, Latest::Failed(e)) => format!("Not installed. Could not check for updates: {e}"),
        (Some(v), Latest::Failed(e)) => format!("Version {v}. Could not check for updates: {e}"),
    }
}

impl Ui {
    fn connect(self: &Rc<Self>, app: &adw::Application) {
        for (index, card) in self.cards.iter().enumerate() {
            card.primary.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| {
                    let card = &ui.cards[index];
                    let open = {
                        let state = card.state.borrow();
                        state.installed.is_some() && state.update().is_none()
                    };
                    if open { ui.open(card.app) } else { ui.enqueue(card.app, Action::Install) }
                }
            ));
            card.cancel.connect_clicked(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_| {
                    let card = &ui.cards[index];
                    card.state.borrow().cancel.store(true, Ordering::Relaxed);
                    card.render();
                }
            ));
        }
        self.refresh.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.check_all()
        ));
        self.update_all.connect_clicked(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            move |_| ui.update_all()
        ));

        for (name, handler) in [
            ("open", Ui::open as fn(&Rc<Ui>, App)),
            ("reinstall", |ui, app| ui.enqueue(app, Action::Install)),
            ("rollback", |ui, app| ui.enqueue(app, Action::Rollback)),
            ("uninstall", Ui::confirm_uninstall),
        ] {
            let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
            action.connect_activate(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_, target| {
                    if let Some(app) = target.and_then(|t| t.str()).and_then(|s| s.parse().ok()) {
                        handler(&ui, app);
                    }
                }
            ));
            self.window.add_action(&action);
        }
        for (name, handler) in [
            ("about", Ui::about as fn(&Rc<Ui>)),
            ("doctor", |ui| worker::run_doctor(ui.events.clone())),
            ("refresh", |ui| ui.check_all()),
            ("close", |ui| ui.window.close()),
        ] {
            let action = gio::SimpleAction::new(name, None);
            action.connect_activate(glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_, _| handler(&ui)
            ));
            self.window.add_action(&action);
        }
        app.set_accels_for_action("win.refresh", &["<Ctrl>r", "F5"]);
        app.set_accels_for_action("win.close", &["<Ctrl>w", "<Ctrl>q"]);

        // Closing mid-install would hide a password prompt or lose a download
        // without a word.
        self.window.connect_close_request(glib::clone!(
            #[weak(rename_to = ui)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_| {
                if ui.cards.iter().all(|c| c.state.borrow().idle()) {
                    return glib::Propagation::Proceed;
                }
                ui.toast("Wait for the current task to finish, or cancel it first");
                glib::Propagation::Stop
            }
        ));
    }

    fn card(&self, app: App) -> Option<&Card> {
        self.cards.iter().find(|c| c.app == app)
    }

    fn toast(&self, message: &str) {
        // Toast titles are Pango markup by default; error text is not.
        self.toasts.add_toast(adw::Toast::builder().title(message).use_markup(false).timeout(6).build());
    }

    fn render(&self) {
        for card in &self.cards {
            card.render();
        }
        let updates = |c: &Card| {
            let s = c.state.borrow();
            s.idle() && s.update().is_some()
        };
        self.update_all.set_visible(self.cards.iter().filter(|c| updates(c)).count() > 1);
        self.refresh.set_sensitive(!self.cards.iter().any(|c| matches!(c.state.borrow().latest, Latest::Checking)));
    }

    fn check_all(&self) {
        for card in &self.cards {
            let mut state = card.state.borrow_mut();
            state.latest = Latest::Checking;
            // The CLI or the timer may have changed things meanwhile.
            state.installed = Store::system().installed(card.app);
            worker::check(card.app, self.events.clone());
        }
        self.render();
    }

    fn update_all(&self) {
        for card in &self.cards {
            let wanted = {
                let state = card.state.borrow();
                state.update().is_some() && !state.installed.as_ref().is_some_and(|i| i.held)
            };
            if wanted {
                self.enqueue(card.app, Action::Install);
            }
        }
    }

    fn enqueue(&self, app: App, action: Action) {
        let Some(card) = self.card(app) else { return };
        {
            let mut state = card.state.borrow_mut();
            if !state.idle() {
                return;
            }
            state.cancel = Arc::default();
            state.activity = if action == Action::Install { Activity::Waiting } else { Activity::Running(None) };
            let job = Job { app, action, cancel: state.cancel.clone() };
            if self.jobs.send(job).is_err() {
                state.activity = Activity::Idle;
            }
        }
        self.render();
    }

    fn handle(&self, event: Event) {
        match event {
            Event::Latest(app, result) => {
                if let Some(card) = self.card(app) {
                    card.state.borrow_mut().latest = match result {
                        Ok(r) => Latest::Known(r.id),
                        Err(e) => Latest::Failed(e.to_string()),
                    };
                }
            }
            Event::Progress(app, progress) => {
                if let Some(card) = self.card(app) {
                    card.state.borrow_mut().activity = Activity::Running(Some(progress));
                }
            }
            Event::Finished(app, action, result) => {
                if let Some(card) = self.card(app) {
                    let mut state = card.state.borrow_mut();
                    state.activity = Activity::Idle;
                    state.installed = Store::system().installed(app);
                    if let (Ok(()), Action::Install, Some(i)) = (&result, action, &state.installed) {
                        // The feed may have moved on since the last check.
                        state.latest = Latest::Known(i.id);
                    }
                }
                match result {
                    Ok(()) => self.toast(&match action {
                        Action::Install => format!("{} is ready", app.name()),
                        Action::Rollback => format!("{} was switched. Automatic updates skip it for now", app.name()),
                        Action::Uninstall => format!("{} was removed", app.name()),
                    }),
                    Err(Error::Cancelled) => {}
                    Err(e @ Error::NotAuthorized) => self.toast(&e.to_string()),
                    Err(e) => self.alert(&format!("{} was not changed", app.name()), &e.to_string()),
                }
            }
            Event::Doctor(checks) => self.show_checks(&checks),
        }
        self.render();
    }

    fn open(self: &Rc<Self>, app: App) {
        match launch::launch(app) {
            Ok(()) => self.toast(&format!("Opening {}", app.name())),
            Err(e) => self.alert(&format!("{} did not start", app.name()), &e.to_string()),
        }
    }

    fn alert(&self, heading: &str, body: &str) {
        let dialog = adw::AlertDialog::new(Some(heading), Some(body));
        dialog.add_response("close", "_Close");
        dialog.present(Some(&self.window));
    }

    fn confirm_uninstall(self: &Rc<Self>, app: App) {
        let dialog = adw::AlertDialog::new(
            Some(&format!("Remove {}?", app.name())),
            Some("All installed versions are deleted. Your settings and projects are kept."),
        );
        dialog.add_responses(&[("cancel", "_Cancel"), ("remove", "_Remove")]);
        dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.connect_response(
            Some("remove"),
            glib::clone!(
                #[weak(rename_to = ui)]
                self,
                move |_, _| ui.enqueue(app, Action::Uninstall)
            ),
        );
        dialog.present(Some(&self.window));
    }

    fn show_checks(&self, checks: &[doctor::Check]) {
        let problems: Vec<&str> = checks.iter().filter(|c| !c.ok).map(|c| c.message.as_str()).collect();
        if problems.is_empty() {
            self.toast("No problems found");
        } else {
            self.alert("Problems found", &problems.join("\n\n"));
        }
    }

    fn about(self: &Rc<Self>) {
        adw::AboutDialog::builder()
            .application_name("Gravity Launcher")
            .application_icon(APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("Hrishikesh Parundekar")
            .license_type(gtk::License::Gpl30)
            .website(WEBSITE)
            .issue_url(ISSUES)
            .comments(
                "Installs and updates Google Antigravity apps on Linux.\n\nThis is an independent project. It is not \
                 affiliated with or endorsed by Google. Antigravity is a trademark of Google LLC.",
            )
            .build()
            .present(Some(&self.window));
    }
}
