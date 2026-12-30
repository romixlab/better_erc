//! The boards that a design links as projects of their own (APP-14): each opens once behind the design, a tab that is
//! closed stays closed, and the design's tab menu opens them again.

use crate::support::{app, copy_with, no_views, options, schematic, settle};
use better_erc::workspace::{LoadState, ProjectName};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{SavedProject, Session};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::{Path, PathBuf};

type App = Harness<'static, BetterErcApp>;

/// A fixture with a device and a probe
const HOST: &str = "short-5_fixture_short";
const MENU: &str = "Open linked boards";
const PLAIN: &str = "i2c-10_non_equal_pull_ups";

const BOARDS: &str = r#"[internals.dut]
project = "dut"

[internals.probe]
schematic = "boards/probe.kicad_sch"
"#;

/// The probe is plugged into the device, which is plugged into the fixture
const CHAIN: &str = r#"
[parts.J2]
internals = "pc-fan-4pin"

[parts."dut/J2"]
internals = "probe:J1"
"#;

/// The device alone
const ONE: &str = r#"
[parts.J2]
internals = "pc-fan-4pin"
"#;

/// The device in both connectors
const TWICE: &str = r#"
[parts.J1]
internals = "dut@A:J1"

[parts.J2]
internals = "dut@B:J1"
"#;

/// A copy of the fixture whose boards are linked as `parts` says: the design and its project file
fn design(scratch: &str, parts: &str) -> (PathBuf, PathBuf) {
    let name = format!("{HOST}/{HOST}");
    let scratch = format!("linked-tabs-{scratch}");
    copy_with(&name, &scratch, &format!("{BOARDS}{parts}"))
}

/// The app that opens linked boards, with `paths` open
fn start(paths: Vec<PathBuf>) -> App {
    let mut options = options(paths, no_views);
    options.session.open_linked = true;
    app(options)
}

/// The app as the next start has it
fn restart(h: App) -> App {
    let text = serde_json::to_string(&h.state().session().saved()).unwrap();
    drop(h);
    let mut next = start(Vec::new());
    for project in serde_json::from_str::<Vec<SavedProject>>(&text).unwrap() {
        next.state().session().reopen(project);
    }
    settle(&mut next);
    next
}

/// The open projects in the order of their tabs, each of them loaded
fn tabs(h: &App) -> Vec<String> {
    let projects = h.state().session().workspace().projects();
    for project in &projects {
        assert_eq!(project.state, LoadState::Ready, "{:?}", project.error);
    }
    projects.iter().map(|p| p.name.to_string()).collect()
}

fn named(name: &str) -> ProjectName {
    ProjectName::new(name).unwrap()
}

fn in_front(session: &Session) -> Option<String> {
    session.focus().scope.project().map(ToString::to_string)
}

fn close(h: &mut App, name: &str) {
    h.state().session().close(&named(name));
    settle(h);
}

fn reload(h: &mut App, name: &str) {
    assert!(h.state().session().workspace().reload(&named(name)));
    settle(h);
}

/// Writes a file of a design and has the app read it
fn write(h: &mut App, file: &Path, text: &str) {
    std::fs::write(file, text).unwrap();
    let session = h.state().session();
    session.workspace().files_changed(&[file.to_path_buf()]);
    settle(h);
}

/// Opens the menu of a tab
fn open_menu(h: &mut App, name: &str) {
    h.get_by_label(name).click_secondary();
    h.run();
}

/// Whether the tab of `name` has the menu entry disabled; the menu is closed again
fn is_entry_off(h: &mut App, name: &str) -> bool {
    open_menu(h, name);
    let is_off = h.get_by_label(MENU).accesskit_node().is_disabled();
    h.key_press(egui::Key::Escape);
    settle(h);
    is_off
}

#[test]
fn a_board_behind_another_opens_too_and_the_design_stays_in_front() {
    let (path, _) = design("chain", CHAIN);
    let h = start(vec![path]);
    assert_eq!(tabs(&h), [HOST, "dut", "probe"]);
    let session = h.state().session();
    assert_eq!(in_front(session).as_deref(), Some(HOST));
    assert_eq!(session.opened_by(&named(HOST)), None);
    for board in ["dut", "probe"] {
        assert_eq!(session.opened_by(&named(board)), Some(named(HOST)));
    }
}

#[test]
fn a_closed_tab_stays_closed() {
    let (path, file) = design("closed", CHAIN);
    let mut h = start(vec![path]);
    close(&mut h, "dut");
    reload(&mut h, HOST);
    assert_eq!(tabs(&h), [HOST, "probe"], "after a reload");
    write(&mut h, &file, &format!("# Again\n{BOARDS}{CHAIN}"));
    assert_eq!(tabs(&h), [HOST, "probe"], "after a change");

    let mut h = restart(h);
    assert_eq!(tabs(&h), [HOST, "probe"], "after a restart");
    let session = h.state().session();
    assert_eq!(session.opened_by(&named("probe")), Some(named(HOST)));
    reload(&mut h, HOST);
    assert_eq!(tabs(&h), [HOST, "probe"], "after a restart and a reload");
}

#[test]
fn a_list_from_before_gets_its_boards() {
    let (path, _) = design("older-list", CHAIN);
    let mut h = start(Vec::new());
    h.state().session().reopen(SavedProject {
        path,
        in_front: true,
        ..SavedProject::default()
    });
    settle(&mut h);
    assert_eq!(tabs(&h), [HOST, "dut", "probe"]);
}

#[test]
fn a_board_linked_later_opens_then() {
    let (path, file) = design("later", ONE);
    let mut h = start(vec![path]);
    assert_eq!(tabs(&h), [HOST, "dut"]);
    write(&mut h, &file, &format!("{BOARDS}{CHAIN}"));
    assert_eq!(tabs(&h), [HOST, "dut", "probe"]);
}

#[test]
fn a_board_linked_twice_opens_once() {
    let (path, _) = design("twice", TWICE);
    let h = start(vec![path]);
    let session = h.state().session();
    let snapshot = session.workspace().snapshot(&named(HOST)).unwrap();
    assert_eq!(snapshot.design.boards.len(), 3);
    assert_eq!(tabs(&h), [HOST, "dut"]);
}

#[test]
fn a_board_that_is_open_opens_no_second_time() {
    let (path, _) = design("open-already", CHAIN);
    // By its schematic: the link leads to the project file
    let dut = path.with_file_name("dut").join("dut.kicad_sch");
    let h = start(vec![dut, path]);
    assert_eq!(tabs(&h), ["dut", HOST, "probe"]);
    let session = h.state().session();
    assert_eq!(session.opened_by(&named("dut")), None);
}

#[test]
fn a_board_that_cannot_be_read_is_no_tab() {
    let (path, _) = design("unreadable", CHAIN);
    let probe = path.with_file_name("boards").join("probe.kicad_sch");
    std::fs::remove_file(probe).unwrap();
    let h = start(vec![path]);
    // The design does not load without it and says why
    let projects = h.state().session().workspace().projects();
    let states: Vec<_> = projects
        .iter()
        .map(|p| (p.name.as_str(), p.state))
        .collect();
    assert_eq!(states, [(HOST, LoadState::Failed)]);
}

#[test]
fn a_board_opens_its_own_links_once_the_person_opens_it() {
    let (path, _) = design("by-hand", ONE);
    let dut = path.with_file_name("dut").join("dut.kicad_sch");
    // The two link each other
    let links = "[internals.host]\nschematic = \"../short-5_fixture_short.kicad_sch\"\n\n\
                 [internals.probe]\nschematic = \"../boards/probe.kicad_sch\"\n\n\
                 [parts.J1]\ninternals = \"host:J1\"\n\n\
                 [parts.J2]\ninternals = \"probe:J1\"\n";
    std::fs::write(dut.with_extension("berc.toml"), links).unwrap();
    let mut h = start(vec![path]);
    assert_eq!(tabs(&h), [HOST, "dut"], "it opens nothing by itself");

    let session = h.state().session().clone();
    let opened = session.open(dut, Vec::new());
    settle(&mut h);
    assert_eq!(opened, named("dut"), "the tab that is there");
    assert_eq!(in_front(&session).as_deref(), Some("dut"));
    assert_eq!(session.opened_by(&opened), None);
    assert_eq!(tabs(&h), [HOST, "dut", "probe"]);
}

#[test]
fn closing_the_design_closes_nothing_else() {
    let (path, _) = design("host-closed", CHAIN);
    let mut h = start(vec![path]);
    close(&mut h, HOST);
    assert_eq!(tabs(&h), ["dut", "probe"]);
    let h = restart(h);
    assert_eq!(tabs(&h), ["dut", "probe"]);
}

#[test]
fn the_setting_turns_it_off_and_on() {
    let (path, _) = design("setting", CHAIN);
    let mut h = app(options(vec![path], no_views));
    assert_eq!(tabs(&h), [HOST]);

    h.get_by_label("Settings…").click();
    settle(&mut h);
    let mut pages = h.get_all_by_label("Projects");
    pages.next().expect("the page of the settings").click();
    drop(pages);
    settle(&mut h);
    h.get_by_label("Open a tab for each linked board").click();
    settle(&mut h);
    assert!(h.state().session().opens_linked());
    assert_eq!(tabs(&h), [HOST, "dut", "probe"], "those of an open design");

    h.get_by_label("Open a tab for each linked board").click();
    settle(&mut h);
    assert!(!h.state().session().opens_linked());
    assert_eq!(tabs(&h).len(), 3, "an open tab stays");
}

#[test]
fn the_tab_menu_opens_the_boards_that_are_closed() {
    let (path, _) = design("menu", CHAIN);
    let mut h = start(vec![path, schematic(PLAIN)]);
    assert!(is_entry_off(&mut h, PLAIN), "it links no board");
    assert!(is_entry_off(&mut h, HOST), "all are open");

    close(&mut h, "dut");
    let session = h.state().session().clone();
    let front = in_front(&session);
    open_menu(&mut h, HOST);
    assert!(!h.get_by_label(MENU).accesskit_node().is_disabled());
    h.get_by_label(MENU).click();
    settle(&mut h);
    assert_eq!(tabs(&h), [HOST, PLAIN, "probe", "dut"]);
    assert_eq!(in_front(&session), front, "what was in front stays there");
}

#[test]
fn the_tab_menu_works_with_the_setting_off() {
    let (path, _) = design("menu-setting-off", CHAIN);
    let mut h = app(options(vec![path], no_views));
    assert_eq!(tabs(&h), [HOST]);
    open_menu(&mut h, HOST);
    h.get_by_label(MENU).click();
    settle(&mut h);
    assert_eq!(tabs(&h), [HOST, "dut", "probe"]);
}

#[test]
fn a_tab_says_which_design_opened_it() {
    let (path, _) = design("origin", ONE);
    let mut h = start(vec![path]);
    h.get_by_label("dut").hover();
    settle(&mut h);
    let text = format!("Opened by {HOST}, which links this board");
    assert!(h.query_all_by_label_contains(&text).count() > 0);
}
