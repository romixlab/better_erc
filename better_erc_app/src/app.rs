//! The window: `ve_app`'s shell with the app's menus and the session behind the views.

use crate::agent;
use crate::open_dialog::Picker;
use crate::pages::{self, Page};
use crate::panels::{FactsDialog, Inspector, ProjectTabs, projects};
use crate::puck::{Puck, PuckOptions};
use crate::session::{self, Focus, Request, Session, SessionOptions, Way};
use crate::views::CircuitView;
use crate::views::states::{self, SELECTOR, Selector};
use better_erc::workspace::{self, ItemRef};
use std::collections::BTreeSet;
use std::path::PathBuf;
use ve_app::{Shell, ShellOptions, Slots};
use ve_basics::StartupGuard;
use ve_basics::actions::{Action, DynamicEntry, DynamicMenu, Fired, Source};
use ve_dash::{Item, Message};
use ve_theme::Tone;
use ve_theme::panel::Shown;
use ve_theme::topbar::Logo;

const OPEN: &str = "file.open";
const OPEN_FOLDER: &str = "file.open_folder";
const OPEN_NETLISTS: &str = "file.open_netlists";
const RELOAD: &str = "file.reload";
const CLOSE: &str = "file.close";
const BACK: &str = "go.back";
const FORWARD: &str = "go.forward";

/// The actions that step through the history, each with its button on the side of a mouse
const STEPS: [(&str, Way, egui::PointerButton); 2] = [
    (BACK, Way::Back, egui::PointerButton::Extra1),
    (FORWARD, Way::Forward, egui::PointerButton::Extra2),
];

/// How much of the page the circuit of a chip gets beside its open tiles
const CIRCUIT_SHARE: f32 = 0.5;
const NOTHING_OPEN: &str = "No project is open";

/// Bumped when the saved layout of an older version no longer fits
const LAYOUT_VERSION: u32 = 2;

/// The item of the bottom bar that says what is selected while the inspector is hidden or on its rail
const SELECTED: &str = "selected";

/// What the app starts with
pub struct AppOptions {
    /// The shell's options, [`shell_options`] unless a test fixes the machine's part of them
    pub shell: ShellOptions,
    pub session: SessionOptions,
    /// Designs to open beside those of the last session
    pub paths: Vec<PathBuf>,
    /// The 3D mouse
    pub puck: PuckOptions,
    /// Finished when the first frame is drawn
    pub guard: Option<StartupGuard>,
}

impl Default for AppOptions {
    fn default() -> AppOptions {
        AppOptions {
            shell: shell_options(),
            session: SessionOptions::default(),
            paths: Vec::new(),
            puck: PuckOptions::default(),
            guard: None,
        }
    }
}

/// The shell's options: the name, the menus, the views of a fresh layout
pub fn shell_options() -> ShellOptions {
    let options = ShellOptions::new(crate::TITLE, ve_basics::build_info!())
        .description("Shows electronics designs with their findings, parts, nets, power and buses.")
        .actions(actions().into_iter().chain(pages::actions()))
        .layout_version(LAYOUT_VERSION)
        .slot_panels(true, true);
    pages::layouts(options)
}

fn actions() -> [Action; 6] {
    [
        Action::new(OPEN, "Open…")
            .group("File")
            .keys(&["Ctrl+O"])
            .help("Open KiCad projects, schematics or boards, or a netlist of another tool, each in a tab of its own"),
        Action::new(OPEN_FOLDER, "Open folder…")
            .group("File")
            .keys(&["Ctrl+Shift+O"])
            .help("Open the one design in a folder"),
        Action::new(OPEN_NETLISTS, "Open netlist files…")
            .group("File")
            .help("Open one design from several files: an Altium EDIF with its WireList, an OrCAD netlist with its library and part list"),
        Action::new(RELOAD, "Reload")
            .group("File")
            .keys(&["F5"])
            .help("Read every open project again; a project whose files change is read again by itself"),
        // Before the pages, whose order starts at 1
        Action::new(BACK, "Go back")
            .group("View")
            .order(-2)
            .keys(&["Alt+Left"])
            .help("Show the page, project, sheet and selection before this one; the back button of the mouse does it too"),
        Action::new(FORWARD, "Go forward")
            .group("View")
            .order(-1)
            .keys(&["Alt+Right"])
            .help("Undo a step back; the forward button of the mouse does it too"),
    ]
}

/// What is selected, as a button that opens the hidden inspector. The bar has its height with or without it, so what is
/// under the pointer stays there. `None` while nothing is selected.
fn selection_item(focus: &Focus) -> Option<Item> {
    // The segment or the field that was clicked is in the selection too, beside its net or its part
    let is_drawn = |i: &&ItemRef| matches!(i.item, workspace::Item::Drawn { .. });
    let own = focus.selection.iter().filter(|i| !is_drawn(i));
    let mut items: Vec<&ItemRef> = own.collect();
    if items.is_empty() {
        items = focus.selection.iter().collect();
    }
    let is_net = |i: &&ItemRef| matches!(i.item, workspace::Item::Net(_));
    let what = match (&items.first()?.item, items.len()) {
        (workspace::Item::Part(part), 1) => part.name.clone(),
        (workspace::Item::Pin { part, pin }, 1) => format!("{}.{}", part.name, pin.name),
        // A net over several boards is one item for each
        (workspace::Item::Net(net), _) if items.iter().all(is_net) => {
            let names = items.iter().map(|i| &i.item);
            match names.collect::<BTreeSet<_>>().len() {
                1 => format!("Net {}", net.name),
                n => format!("{n} nets"),
            }
        }
        (workspace::Item::Drawn { drawn, .. }, 1) => format!("1 {}", drawn.kind.title()),
        (_, 1) => "1 item".into(),
        (_, n) => format!("{n} items"),
    };
    let item = Item::button(SELECTED, format!("{what} selected: open the inspector"));
    Some(
        item.hover("The inspector on the right is closed. It has the details of what is selected."),
    )
}

/// The eframe app
pub struct BetterErcApp {
    shell: Shell,
    session: Session,
    picker: Picker,
    /// Whether the left and the right panel are there
    panels: [bool; 2],
    inspector: Inspector,
    facts: FactsDialog,
    selector: Selector,
    puck: Puck,
    guard: Option<StartupGuard>,
}

impl BetterErcApp {
    /// Sets up the window and opens the projects of the last session, then those of the options
    pub fn new(cc: &eframe::CreationContext<'_>, options: AppOptions) -> BetterErcApp {
        if let Some(state) = &cc.wgpu_render_state {
            paint_canvas::install(&cc.egui_ctx, state);
        }
        let mut shell_options = options.shell;
        let panels = shell_options.shell.slot_panels;
        if let Some(icon) = ve_basics::load_icon(&cc.egui_ctx, "app-icon", crate::ICON_PNG) {
            // The options hold no texture handle, so the icon stays for the life of the app
            let source = egui::load::SizedTexture::from_handle(&icon);
            cc.egui_ctx
                .data_mut(|d| d.insert_temp(egui::Id::unique("app-icon"), icon));
            shell_options = shell_options.logo(Logo::Image(source.into()));
        }

        let (session, events) = Session::new(options.session);
        let shell = Shell::new(cc, session.context(), shell_options);
        session.show_events(
            events,
            session::Bar {
                jobs: shell.jobs().clone(),
                messages: shell.messages().clone(),
            },
            &cc.egui_ctx,
        );
        if let Some(opens) = cc.storage.and_then(session::load_open_linked) {
            session.set_opens_linked(opens);
        }
        for project in cc.storage.map(session::load).unwrap_or_default() {
            session.reopen(project);
        }
        for path in options.paths {
            session.open(path, Vec::new());
        }
        if let Some(moved) = options.guard.as_ref().and_then(|g| g.recovered.as_ref()) {
            let text = format!(
                "The last start failed before the window showed: this one began with the defaults. The old state is in {}",
                moved.display()
            );
            shell.messages().push(Message::new(Tone::Warn, text));
        }
        if let Some(storage) = cc.storage {
            session.show_page_panel(session::load_page_panel(storage));
        }
        let picker = Picker::new(session.clone());
        BetterErcApp {
            shell,
            session,
            picker,
            panels,
            inspector: Inspector::default(),
            facts: FactsDialog::default(),
            selector: Selector::default(),
            puck: Puck::new(options.puck),
            guard: options.guard,
        }
    }

    /// The shell the app draws in
    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    /// What the views share
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The 3D mouse
    pub fn puck(&self) -> &Puck {
        &self.puck
    }

    /// The 3D mouse, for a test that waits for its events
    pub fn puck_mut(&mut self) -> &mut Puck {
        &mut self.puck
    }

    /// The menus follow the open projects
    fn set_menus(&mut self) {
        let projects = self.session.workspace().projects();
        let actions = self.shell.actions_mut();
        let open = match projects.is_empty() {
            true => Err(NOTHING_OPEN.into()),
            false => Ok(()),
        };
        actions.set_enabled(RELOAD, open);
        for (id, way, _) in STEPS {
            actions.set_enabled(id, self.session.can_go(way).map_err(Into::into));
        }
        actions.set_checked(pages::PANEL, self.session.shows_page_panel());
        let entries = projects.iter().map(|p| {
            DynamicEntry::new(p.name.to_string(), p.name.to_string())
                .tooltip(format!("Close {}", p.path.display()))
        });
        let close = DynamicMenu::new(CLOSE, "File/Close")
            .when_empty("No project", NOTHING_OPEN)
            .entries(entries);
        actions.set_dynamic(close);
    }

    /// The page that shows, or that the next frame shows
    fn page(&self) -> Page {
        let picked = self.shell.chrome().place().and_then(Page::of_key);
        let page = picked.or_else(|| Page::of_key(self.shell.page()));
        page.unwrap_or(Page::ALL[0])
    }

    /// The buttons on the side of the mouse fire the actions of the history, wherever the pointer is
    fn follow_mouse(&mut self, ctx: &egui::Context) {
        for (id, _, button) in STEPS {
            if ctx.input(|i| i.pointer.button_pressed(button))
                && let Err(refused) = self.shell.actions_mut().trigger(id, Source::Code)
            {
                // As the shell says it for a key
                let why = Message::new(Tone::Neutral, refused.to_string());
                self.shell.messages().push(why);
            }
        }
    }

    fn step(&mut self, way: Way) {
        if let Some(page) = self.session.go(way, self.page()) {
            self.shell.chrome_mut().pick_place(page.key());
        }
    }

    fn run(&mut self, fired: &Fired) {
        match (fired.id, &fired.key) {
            (OPEN, _) => self.picker.open_files(),
            (OPEN_FOLDER, _) => self.picker.open_folder(),
            (OPEN_NETLISTS, _) => self.picker.open_netlists(),
            (BACK, _) => self.step(Way::Back),
            (FORWARD, _) => self.step(Way::Forward),
            (RELOAD, _) => {
                let workspace = self.session.workspace();
                for project in workspace.projects() {
                    workspace.reload(&project.name);
                }
            }
            (CLOSE, Some(key)) => {
                let projects = self.session.workspace().projects();
                if let Some(p) = projects.iter().find(|p| p.name.to_string() == *key) {
                    self.session.apply([Request::Close(p.name.clone())]);
                }
            }
            (pages::PANEL, _) => {
                let shows = self.session.shows_page_panel();
                self.session.apply([Request::ShowPagePanel(!shows)]);
            }
            (id, _) if let Some(page) = Page::of_action(id) => {
                self.shell.chrome_mut().pick_place(page.key());
            }
            (id, _) => log::error!("the action {id} does nothing"),
        }
    }
}

impl Drop for BetterErcApp {
    fn drop(&mut self) {
        self.session.end();
    }
}

impl eframe::App for BetterErcApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.shell, ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.session.offer_linked();
        self.set_menus();
        self.follow_mouse(ui.ctx());
        let session = &self.session;
        crate::draw::share_board_colours(ui.ctx(), session);
        let inks = crate::draw::BoardInks::of(ui);
        let tabs = ProjectTabs::of(session);
        let mut closed = None;
        let mut asked = Vec::new();
        let mut switched = Vec::new();
        let ctx = ui.ctx().clone();
        self.puck.begin(&ctx);
        let mut slots = Slots::new()
            .settings(|s| {
                crate::views::sheets::settings(s, &ctx);
                self.puck.settings(s);
                projects::settings(s, session);
            })
            .documents(tabs.strip(&inks))
            .bottom_content(SELECTOR, |ui| {
                self.selector.show(ui, session, &mut switched);
            });
        for item in states::selector_items(session) {
            slots = slots.bottom_left(item);
        }
        if self.panels[1]
            && self.shell.chrome().right_panel_state().shown != Shown::Open
            && let Some(item) = selection_item(&session.focus())
        {
            slots = slots.bottom_left(item);
        }
        if self.panels[0] {
            let places = pages::places(session, self.shell.page(), |page| {
                self.shell.is_page_empty(page)
            });
            slots = slots
                .nav(pages::TITLE, places, |ui, page| {
                    closed = pages::empty(ui, page)
                })
                .place_panel(|ui, page| pages::panel(ui, session, page, &mut asked));
        }
        if self.panels[1] {
            slots = slots.right("Inspector", |ui| self.inspector.show(ui, session));
        }
        let out = self.shell.show(ui, slots);
        session.apply(tabs.requests(&out.documents));
        let facts_asked = tabs.facts_asked(&out.documents);
        session.apply(asked);
        session.apply(switched);
        if let Some(page) = closed {
            self.shell.open_widget(page.view());
        }
        for fired in &out.fired {
            self.run(fired);
        }
        self.puck.end(&ctx, self.shell.actions_mut());
        if out.bottom.clicked.as_deref() == Some(SELECTED) {
            // Each turn of the action goes one on: from the rail to hidden, from hidden to open
            let turns = match self.shell.chrome().right_panel_state().shown {
                Shown::Open => 0,
                Shown::Hidden => 1,
                Shown::Rail => 2,
            };
            let actions = self.shell.actions_mut();
            for _ in 0..turns {
                if let Err(why) = actions.trigger(ve_app::RIGHT_PANEL, Source::Code) {
                    log::error!("the inspector cannot open: {why}");
                }
            }
        }
        if let Some(project) = out.bottom.action.as_deref().and_then(session::reload_asked) {
            self.session.workspace().reload(&project);
        }
        if let Some(page) = self.session.take_page() {
            self.shell.chrome_mut().pick_place(page.key());
        }
        if let Some(chip) = self.session.take_circuit() {
            let view = Box::new(CircuitView::of(chip));
            let side = ve_app::Side::Right;
            self.shell.open_widget_beside(view, side, CIRCUIT_SHARE);
        }
        if self.session.take_open_files() {
            self.picker.open_files();
        }
        if let Some(project) = facts_asked {
            self.facts.open(&self.session, project);
        }
        self.facts.show(ui.ctx(), &self.session);
        self.picker.show(ui.ctx());
        agent::show_question(ui.ctx(), &self.session);
        self.session.record(self.page());
        if self.session.end_frame() {
            ui.ctx().request_repaint();
        }
        if let Some(guard) = self.guard.take() {
            guard.first_frame_done();
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.shell.raw_input_hook(ctx, raw_input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut self.shell, storage);
        session::save(storage, &self.session.saved());
        session::save_page_panel(storage, self.session.shows_page_panel());
        session::save_open_linked(storage, self.session.opens_linked());
    }

    fn persist_egui_memory(&self) -> bool {
        self.shell.persist_egui_memory()
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.shell.clear_color(visuals)
    }
}
