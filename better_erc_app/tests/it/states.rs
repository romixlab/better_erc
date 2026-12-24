//! The States page (VIEW-57), the bottom bar's selector (APP-9) and the states of the project file (NET-29).

use crate::support::{app, copy, copy_with, nets_view, options, schematic, settle, settle_until};
use better_erc::workspace::query::Supply;
use better_erc::workspace::states::{ALL_ON, OFF, ProjectState, SwitchKey, SwitchKind};
use better_erc::workspace::{Scope, Snapshot};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{Request, StateChange};
use better_erc_app::views::StatesView;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ve_app::Layout;

/// A host with a sensor board linked to it
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// The button that writes the switches as they are now to the project file
const SAVE_AS: &str = "Save as a state…";

/// USB feeds U1, which makes +3V3; the MCU switches +3V3_SENS from it
const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const SLEEP: &str = "[states.sleep]\noff = [\"+3V3_SENS\"]\nvoltages = { \"+3V3\" = 1.8 }\n";
const NAME_FIELD: &str = "Name of the state";

fn states_view() -> Layout {
    Layout::tabs_of(vec![Box::<StatesView>::default()])
}

/// The app on the States page
fn open(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    app(options(paths, states_view))
}

/// The app on another page, where only the bottom bar has the state
fn open_elsewhere(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    app(options(paths, nets_view))
}

/// The app on a copy of the sensors design with this project file, and the file
fn open_copy(scratch: &str, project_file: &str) -> (Harness<'static, BetterErcApp>, PathBuf) {
    let (path, file) = copy_with(SENSORS, scratch, project_file);
    (open(vec![path]), file)
}

fn snapshot(h: &Harness<'static, BetterErcApp>) -> Arc<Snapshot> {
    let workspace = h.state().session().workspace();
    workspace.snapshot(&workspace.projects()[0].name).unwrap()
}

fn has_state(h: &Harness<'static, BetterErcApp>, name: &str) -> bool {
    snapshot(h).named_states().iter().any(|s| s.name == name)
}

/// The state the only open project is shown in
fn state(h: &Harness<'static, BetterErcApp>) -> ProjectState {
    let projects = h.state().session().workspace().projects();
    projects[0].product_state.clone()
}

fn show_state(h: &mut Harness<'static, BetterErcApp>, change: StateChange) {
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    session.apply([Request::State(project, change)]);
    settle(h);
}

/// Clicks a switch or a state to choose, not the item of the bar with the same text
fn choose(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    let label = label.to_owned();
    h.get_by(move |n| n.toggled().is_some() && n.label().as_deref() == Some(label.as_str()))
        .click();
    settle(h);
}

/// The supply of a rail in the state now, and its voltage
fn rail(h: &Harness<'static, BetterErcApp>, name: &str) -> (Supply, Option<f64>) {
    let on = h.state().session().workspace().select(&Scope::Workspace);
    let graphs = on.power();
    let mut rails = graphs.iter().flat_map(|g| &g.rails);
    let rail = rails.find(|r| r.net.name == name).expect("a rail");
    (rail.supply.clone(), rail.volts)
}

fn click(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn enter(h: &mut Harness<'static, BetterErcApp>, field: &str, text: &str) {
    h.get_by_label(field).focus();
    h.run();
    h.get_by_label(field).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    settle(h);
}

#[test]
fn a_state_is_named_in_the_project_file_and_removed() {
    let (mut h, file) = open_copy("states-new", "");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    enter(&mut h, "Voltage of +3V3", "1.8");
    h.snapshot("states_dialog");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| has_state(h, "sleep"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SLEEP);
    click(&mut h, "Edit sleep…");
    click(&mut h, "Remove…");
    click(&mut h, "Remove state");
    settle_until(&mut h, "the reload", |h| !has_state(h, "sleep"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
}

#[test]
fn a_state_of_the_project_file_applies_and_keeps_the_other_switches() {
    let (mut h, _) = open_copy("states-given", SLEEP);
    choose(&mut h, "sleep");
    assert_eq!(state(&h).name.as_deref(), Some("sleep"));
    assert!(matches!(rail(&h, "+3V3_SENS").0, Supply::Off { .. }));
    let (supply, volts) = rail(&h, "+3V3");
    assert!(matches!(supply, Supply::On), "{supply:?}");
    assert_eq!(volts, Some(1.8));
    h.snapshot("states_named");
    choose(&mut h, ALL_ON);
    assert_eq!(state(&h), ProjectState::default());
    assert!(matches!(rail(&h, "+3V3_SENS").0, Supply::On));
}

#[test]
fn every_project_has_off_and_all_on() {
    let mut h = open(vec![schematic(SENSORS)]);
    choose(&mut h, OFF);
    assert_eq!(state(&h).name.as_deref(), Some(OFF));
    assert!(matches!(rail(&h, "+3V3").0, Supply::Off { .. }));
    choose(&mut h, ALL_ON);
    assert!(state(&h).is_everything_on());
    // Neither is the project file's, so neither can be changed or removed
    assert!(h.query_by_label("Edit Off…").is_none());
    assert!(h.query_by_label("Edit All on…").is_none());
}

#[test]
fn a_state_cannot_take_the_name_of_a_given_one() {
    for (scratch, name, says) in [
        ("states-off", "off", "Off is a state every project has"),
        ("states-on", "all on", "All on is a state every project has"),
    ] {
        let (mut h, file) = open_copy(scratch, "");
        click(&mut h, SAVE_AS);
        enter(&mut h, NAME_FIELD, name);
        click(&mut h, "+3V3_SENS is off");
        h.get_by_label(says);
        assert!(is_save_off(&h));
        assert!(!file.exists());
    }
}

#[test]
fn the_switches_now_are_saved_as_a_state_with_its_description() {
    let (mut h, file) = open_copy("states-switches", "");
    choose(&mut h, "+3V3_SENS");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "shelf");
    enter(&mut h, "Description of the state", "Sensors unpowered");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| has_state(h, "shelf"));
    let snapshot = snapshot(&h);
    let shelf = &snapshot.named_states()[0];
    assert_eq!(shelf.def.description.as_deref(), Some("Sensors unpowered"));
    let off = SwitchKey::supply("+3V3_SENS");
    assert_eq!(shelf.changed.iter().collect::<Vec<_>>(), [&off]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("[states.shelf]\n"), "{text}");
    h.get_by_label("Sensors unpowered");
}

#[test]
fn a_switch_of_the_page_keeps_the_others() {
    let mut h = open(vec![schematic(SENSORS)]);
    choose(&mut h, "+3V3_SENS");
    choose(&mut h, "J1");
    let both = [SwitchKey::source("J1"), SwitchKey::supply("+3V3_SENS")];
    assert_eq!(state(&h).changed, both.into_iter().collect());
    // J1 took the supply of U1 away, and with it what the MCU switches
    h.get_by_label("no effect");
    choose(&mut h, "J1");
    let one = [SwitchKey::supply("+3V3_SENS")];
    assert_eq!(state(&h).changed, one.into_iter().collect());
    assert!(h.query_by_label("no effect").is_none());
}

#[test]
fn a_rail_that_is_off_says_because_of_what() {
    let mut h = open(vec![schematic(SENSORS)]);
    assert!(h.query_by_label_contains("Because of").is_none());
    show_state(&mut h, StateChange::Toggle(SwitchKey::supply("+3V3_SENS")));
    h.get_by_label("Switched off itself: +3V3_SENS off");
    show_state(&mut h, StateChange::Toggle(SwitchKey::supply("+3V3_SENS")));
    show_state(&mut h, StateChange::Toggle(SwitchKey::source("J1")));
    assert!(h.query_all_by_label("Because of J1 absent").count() > 0);
}

#[test]
fn the_filter_leaves_the_switches_and_rails_with_its_text() {
    let mut h = open(vec![schematic(SENSORS)]);
    let has = |h: &Harness<'static, BetterErcApp>, label: &str| {
        let label = label.to_owned();
        let is_it = move |n: &egui_kittest::kittest::AccessKitNode<'_>| {
            n.toggled().is_some() && n.label().as_deref() == Some(label.as_str())
        };
        h.query_by(is_it).is_some()
    };
    let filter = |h: &mut Harness<'static, BetterErcApp>, text: &str| {
        h.get_by_role(Role::TextInput).focus();
        h.run();
        h.get_by_role(Role::TextInput).type_text(text);
        settle(h);
    };
    assert!(has(&h, "J1"));
    filter(&mut h, "SENS");
    assert!(has(&h, "+3V3_SENS"));
    filter(&mut h, "NOTHING");
    assert!(!has(&h, "+3V3_SENS"));
    assert!(!has(&h, "J1"));
    assert!(has(&h, ALL_ON), "the states stay");
}

#[test]
fn a_detached_board_takes_its_rails_with_it() {
    let mut h = open(vec![schematic(LINKED)]);
    let board = |h: &Harness<'static, BetterErcApp>| {
        let snapshot = snapshot(h);
        let mut switches = snapshot.switches().iter();
        let board = switches.find(|s| s.key.kind == SwitchKind::Board);
        board.expect("a switch of the linked board").clone()
    };
    let board = board(&h);
    h.snapshot("states_linked");
    choose(&mut h, &board.label);
    let changed = state(&h).changed;
    assert_eq!(changed.iter().collect::<Vec<_>>(), [&board.key]);
    h.get_by_label_contains("Without the rails of what is detached");
    let on = h.state().session().workspace().select(&Scope::Workspace);
    let graphs = on.power();
    let of_board = |name: &str| name.starts_with(&format!("{}/", board.label));
    let mut rails = graphs.iter().flat_map(|g| &g.rails);
    assert!(rails.all(|r| !of_board(&r.net.name)));
    choose(&mut h, &board.label);
    assert!(state(&h).is_everything_on());
}

#[test]
fn a_switch_with_the_name_of_its_item_shows_it_once() {
    let mut h = open(vec![schematic(SENSORS)]);
    // The name stands between the switch and its position, and a click on it selects the connector
    let position = h.get_by_label("present").rect();
    let is_before = |n: &egui_kittest::Node<'_>| {
        let at = n.rect();
        n.accesskit_node().toggled().is_none()
            && at.y_range().contains(position.center().y)
            && at.right() <= position.left()
    };
    {
        let mut names = h.query_all_by_label("J1").filter(is_before);
        let name = names.next().expect("the name before the position");
        assert!(names.next().is_none(), "the name shows once");
        name.click();
    }
    settle(&mut h);
    assert!(state(&h).is_everything_on(), "the name turns no switch");
    choose(&mut h, "J1");
    h.get_by_label("absent");
}

#[test]
fn a_supply_names_what_drives_it_after_its_own_name() {
    let h = open(vec![schematic(SENSORS)]);
    assert!(h.query_all_by_label("by").count() > 0);
}

#[test]
fn the_selector_turns_switches_and_keeps_the_others() {
    let mut h = open_elsewhere(vec![schematic(SENSORS)]);
    assert!(h.query_by_label("Switched").is_none());
    click(&mut h, ALL_ON);
    choose(&mut h, "+3V3_SENS");
    choose(&mut h, "J1");
    let both = [SwitchKey::source("J1"), SwitchKey::supply("+3V3_SENS")];
    assert_eq!(state(&h).changed, both.into_iter().collect());
    h.get_by_label("Switched");
    h.get_by_label("J1 absent, +3V3_SENS off");
    assert!(h.query_all_by_label("supply off").count() > 0);
    h.snapshot("states_selector");
    choose(&mut h, ALL_ON);
    assert!(state(&h).is_everything_on());
    assert!(h.query_by_label("Switched").is_none());
}

#[test]
fn the_selector_chooses_a_named_state_and_leads_to_the_page() {
    let path = copy(SENSORS, "states-selector", SLEEP);
    let mut options = options(vec![path], nets_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    click(&mut h, ALL_ON);
    choose(&mut h, "sleep");
    assert_eq!(state(&h).name.as_deref(), Some("sleep"));
    // The bar says it, and the list is closed
    click(&mut h, "sleep");
    click(&mut h, "States page");
    h.get_by_label(SAVE_AS);
}

#[test]
fn a_name_that_is_taken_cannot_be_saved() {
    let (mut h, file) = open_copy("states-taken", SLEEP);
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    h.get_by_label("The project file has a state sleep already");
    assert!(h.get_by_label("Save").accesskit_node().is_disabled());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SLEEP);
}

#[test]
fn a_text_that_is_no_voltage_is_refused_in_the_dialog() {
    let (mut h, file) = open_copy("states-wrong", "");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    enter(&mut h, "Voltage of +3V3", "three");
    h.get_by_label_contains("\"three\" is not a number of volts");
    enter(&mut h, "Another net for the state", "NO_SUCH_NET");
    h.get_by_label("The project's boards have no net NO_SUCH_NET");
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Save").is_none());
    assert!(!file.exists());
}

/// Types into a field and leaves the text there, not set
fn type_into(h: &mut Harness<'static, BetterErcApp>, field: &str, text: &str) {
    h.get_by_label(field).focus();
    h.run();
    h.get_by_label(field).type_text(text);
    h.run();
}

fn is_save_off(h: &Harness<'static, BetterErcApp>) -> bool {
    h.get_by_label("Save").accesskit_node().is_disabled()
}

#[test]
fn escape_in_a_field_takes_only_its_text_back() {
    let (mut h, _) = open_copy("states-escape", "");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    for field in ["Voltage of +3V3", "Another net for the state"] {
        type_into(&mut h, field, "1.");
        h.key_press(Key::Escape);
        settle(&mut h);
        let value = h.get_by_label(field).accesskit_node().value();
        assert_eq!(value.unwrap_or_default(), "", "{field}");
        assert!(!is_save_off(&h), "the draft stays");
    }
    // With no text to take back it closes the dialog
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("Save").is_none());
}

#[test]
fn a_refused_text_keeps_save_off_while_it_shows() {
    let (mut h, _) = open_copy("states-refused", "");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    enter(&mut h, "Voltage of +3V3", "three");
    enter(&mut h, "Voltage of +3V3_SENS", "3");
    h.get_by_label_contains("\"three\" is not a number of volts");
    assert!(is_save_off(&h));
    h.get_by_label("Voltage of +3V3").focus();
    h.run();
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label_contains("\"three\"").is_none());
    assert!(!is_save_off(&h));
}

#[test]
fn a_refused_text_is_gone_from_the_next_dialog() {
    let (mut h, _) = open_copy("states-next", "");
    click(&mut h, SAVE_AS);
    enter(&mut h, "Voltage of +3V3", "three");
    click(&mut h, "Cancel");
    click(&mut h, SAVE_AS);
    let value = h.get_by_label("Voltage of +3V3").accesskit_node().value();
    assert_eq!(value.unwrap_or_default(), "");
}

/// Edits `sleep` while another program writes `text` to the project file, which is read again
fn edit_while_it_changes(scratch: &str, text: &str, says: &str) {
    let start = "[states.sleep]\noff = [\"+3V3_SENS\"]\n";
    let (mut h, file) = open_copy(scratch, start);
    click(&mut h, "Edit sleep…");
    assert!(!is_save_off(&h));
    std::fs::write(&file, text).unwrap();
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    session.apply(vec![Request::Reload(project)]);
    settle_until(&mut h, "the reason", |h| h.query_by_label(says).is_some());
    assert!(is_save_off(&h));
    let remove = h.get_by_label("Remove…");
    assert!(remove.accesskit_node().is_disabled());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn a_state_that_changed_in_the_file_is_not_written_over() {
    let says = "The project file says something else of sleep now: cancel, and edit it again";
    edit_while_it_changes("states-newer", SLEEP, says);
}

#[test]
fn a_state_that_left_the_file_is_not_written_back() {
    let says = "The project file has no state sleep now";
    edit_while_it_changes("states-gone", "# none\n", says);
}

#[test]
fn an_edit_of_a_file_that_changed_is_refused_with_the_reason() {
    let (mut h, file) = open_copy("states-changed", "# old\n");
    click(&mut h, SAVE_AS);
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    std::fs::write(&file, "# new\n").unwrap();
    click(&mut h, "Save");
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# new\n");
}

#[test]
fn an_empty_design_has_no_rail_to_state() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("copies/states-empty");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("empty.kicad_sch");
    let text = r#"(kicad_sch (version 20231120) (generator "eeschema") (generator_version "8.0")
  (uuid "b1c12000-0000-4000-8000-0000000009ff") (paper "A4") (lib_symbols)
  (sheet_instances (path "/" (page "1"))))
"#;
    std::fs::write(&path, text).unwrap();
    let mut h = open(vec![path]);
    h.get_by_label("No linked board");
    click(&mut h, SAVE_AS);
    h.get_by_label("The design has no rail: name a net below.");
    assert!(h.get_by_label("Save").accesskit_node().is_disabled());
}

#[test]
fn a_design_without_a_source_has_nothing_to_take_away() {
    let mut h = open_elsewhere(vec![schematic("bom-10_values")]);
    click(&mut h, ALL_ON);
    h.get_by_label("Nothing to switch");
    assert!(h.get_by_label(OFF).accesskit_node().is_disabled());
}

#[test]
fn without_a_project_the_selector_is_off() {
    let h = open_elsewhere(Vec::new());
    assert!(h.get_by_label(ALL_ON).accesskit_node().is_disabled());
}
