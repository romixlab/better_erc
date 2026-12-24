//! The Compare page (VIEW-50): the open design against another revision of it.

use crate::support::{
    SENSORS_OFF, app, copy, options, schematic, sensors_off_and, settle, wrong_icons,
};
use better_erc::Severity;
use better_erc::diff::revision::Revision;
use better_erc::workspace::Scope;
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::{Query, Request, Session};
use better_erc_app::views::{
    CompareFilter, CompareFindingsQuery, CompareQuery, CompareView, FindingRows, RowChange,
};
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use ve_app::Layout;

type App = Harness<'static, BetterErcApp>;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
/// A board with another linked to it, `sensor`, which has the pull-ups of the bus
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const FIELD: &str = "Revision to compare with";

/// The names of the rows between [`DESIGN`] and what [`changed`] makes of it, by hand: the label at R4 has another
/// name, so its pin moves from `/B_SDA` to a net of its own; R2 has another value, so it leaves one BOM line for another
const NETS: [&str; 1] = ["/C_SDA"];
const PARTS: [&str; 1] = ["R2"];
const BOM: [&str; 2] = ["4.7k", "10k"];
const CHANGES: usize = NETS.len() + PARTS.len() + BOM.len();
/// Accepts a finding of [`DESIGN`]
const WAIVER: &str = r#"[[waiver]]
fingerprint = "I2C-11:net +3V3_SENS|net /A_SCL|net /A_SDA"
who = "Jane Doe"
date = 2026-11-01
reason = "Only on the first samples"
"#;

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<CompareView>::default()])
}

/// A copy of the design with one label and one value changed
fn changed(scratch: &str) -> PathBuf {
    let path = copy(DESIGN, scratch, SENSORS_OFF);
    let edits = [
        (
            r#"(label "B_SDA" (at 203.2 125.73 0)"#,
            r#"(label "C_SDA" (at 203.2 125.73 0)"#,
        ),
        (
            r#"(property "Value" "4.7k" (at 102.35 122.92 0)"#,
            r#"(property "Value" "10k" (at 102.35 122.92 0)"#,
        ),
    ];
    edit(&path, &edits);
    path
}

/// Replaces texts of a file that are there once
fn edit(path: &Path, edits: &[(&str, &str)]) {
    let mut text = std::fs::read_to_string(path).unwrap();
    for (from, to) in edits {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(path, text).unwrap();
}

/// A copy of [`LINKED`] where a pull-up of the linked board has another value
fn sensor_changed(scratch: &str) -> PathBuf {
    let path = copy(LINKED, scratch, "");
    let value = |value: &str| format!(r#"(property "Value" "{value}" (at 127 30 0)"#);
    let sensor = path.with_file_name("boards").join("sensor.kicad_sch");
    edit(&sensor, &[(&value("4k7"), &value("10k"))]);
    path
}

fn session(h: &App) -> Session {
    h.state().session().clone()
}

fn compare_with(h: &mut App, old: Revision) {
    let session = session(h);
    let project = session.focus().scope.project().unwrap().clone();
    session.apply([Request::CompareWith(project, Some(old))]);
    settle(h);
}

/// The view alone, the changed copy compared with the design it was
fn compared(scratch: &str) -> App {
    let mut h = app(options(vec![changed(scratch)], view));
    compare_with(&mut h, Revision::Path(schematic(DESIGN)));
    h
}

/// The findings that the project in front has new and not any more since `old`, asked without the page
fn findings_since(h: &App, old: Revision) -> FindingRows {
    let session = session(h);
    let selection = session.workspace().select(&session.focus().scope);
    CompareFindingsQuery { old }
        .run(&selection)
        .unwrap()
        .unwrap()
}

/// How many rows the page has for [`changed`]
fn total(h: &App) -> usize {
    CHANGES
        + findings_since(h, Revision::Path(schematic(DESIGN)))
            .rows
            .len()
}

/// The Compare page with its panel
fn page(path: PathBuf) -> App {
    let mut options = options(vec![path], view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    let title = Page::Compare.title();
    h.get_all_by_label(title).next().unwrap().click();
    settle(&mut h);
    h
}

/// Clicks a group of the panel. `Nets` and `Parts` are pages too: the groups stand in one column.
fn click_group(h: &mut App, label: &str) {
    let left = h.get_by_label("BOM lines").rect().left();
    let group = h
        .get_all_by_label(label)
        .find(|node| (node.rect().left() - left).abs() < 0.5);
    group.expect("a group of the panel").click();
    settle(h);
}

fn click_at(h: &mut App, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(h);
}

fn is_there(h: &App, label: &str) -> bool {
    h.query_all_by_label(label).count() > 0
}

/// A row's name, in the first column: a part is also in the cells of its BOM lines
fn name_cell<'a>(h: &'a App, name: &'a str) -> Option<Node<'a>> {
    let end = h.get_by_label("Change").rect().left();
    h.query_all_by_label(name)
        .find(|node| node.rect().left() < end)
}

/// Which of the rows' names show
fn shown(h: &App) -> Vec<&'static str> {
    let all = NETS.into_iter().chain(PARTS).chain(BOM);
    all.filter(|name| name_cell(h, name).is_some()).collect()
}

fn type_revision(h: &mut App, text: &str) {
    h.get_by_label(FIELD).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.run();
    if !text.is_empty() {
        h.get_by_label(FIELD).type_text(text);
        h.run();
    }
    h.key_press(Key::Enter);
    settle(h);
}

fn older(h: &App) -> Option<Revision> {
    let session = session(h);
    session.compared_with(&session.focus().scope)
}

#[test]
fn the_changes_show_by_kind_with_their_counts() {
    let mut h = compared("compare-kinds");
    assert_eq!(wrong_icons(&mut h), BTreeSet::new());
    assert_eq!(shown(&h).len(), CHANGES);
    for head in ["Fold Nets: 1", "Fold Parts: 1", "Fold BOM lines: 2"] {
        h.get_by_label(head);
    }
    let total = total(&h);
    h.get_by_label(&format!("Fold Findings: {}", total - CHANGES));
    h.get_by_label(&format!("{total} of {total}"));
    // The pin that went to another net is one change, not one of each net
    h.get_by_label("moved");
    h.get_by_label("1 pin: R4.2, /C_SDA is new");
    h.get_by_label("/B_SDA");
    h.get_by_label("Value: 4.7k");
    h.get_by_label("Value: 10k");
    h.get_by_label("4 → 3 parts");
    h.snapshot("compare");

    h.get_by_label("Fold Nets: 1").click();
    settle(&mut h);
    assert_eq!(shown(&h), ["R2", "4.7k", "10k"]);
    h.get_by_label("Show Nets: 1").click();
    settle(&mut h);
    assert_eq!(shown(&h).len(), CHANGES);
}

#[test]
fn the_rows_are_those_of_the_query() {
    let h = compared("compare-query");
    let session = session(&h);
    let selection = session.workspace().select(&session.focus().scope);
    let old = Revision::Path(schematic(DESIGN));
    let changes = CompareQuery { old }.run(&selection).unwrap().unwrap();
    let of = |kind| {
        let rows = changes.rows.iter().filter(move |row| row.kind == kind);
        rows.map(|row| row.name.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(of(CompareFilter::Nets), NETS);
    assert_eq!(of(CompareFilter::Parts), PARTS);
    assert_eq!(of(CompareFilter::Bom), BOM);
    // Each net and part can be selected, a BOM line is no item
    for row in &changes.rows {
        let is_item = row.kind != CompareFilter::Bom;
        assert_eq!(row.found.is_some(), is_item, "{}", row.name);
    }
}

#[test]
fn a_group_of_the_panel_filters_the_page_and_a_second_click_does_not() {
    let mut h = page(changed("compare-panel"));
    compare_with(&mut h, Revision::Path(schematic(DESIGN)));
    h.snapshot("compare_panel");
    let total = total(&h);
    let groups = [
        ("Nets", NETS.as_slice()),
        ("Parts", PARTS.as_slice()),
        ("BOM lines", BOM.as_slice()),
    ];
    for (group, rows) in groups {
        click_group(&mut h, group);
        assert_eq!(shown(&h), rows, "{group}");
        h.get_by_label(&format!("Clear the page's filter: {group}"));
        h.get_by_label(&format!("{} of {total}", rows.len()));
        click_group(&mut h, group);
        assert_eq!(shown(&h).len(), CHANGES, "{group}");
    }
}

#[test]
fn a_click_on_a_name_selects_it() {
    let mut h = compared("compare-select");
    for name in ["/C_SDA", "R2"] {
        name_cell(&h, name).unwrap().click();
        settle(&mut h);
        let selection = session(&h).focus().selection;
        let selected: Vec<String> = selection.iter().map(ToString::to_string).collect();
        assert_eq!(selected.len(), 1, "{selected:?}");
        assert!(selected[0].ends_with(name), "{selected:?}");
    }
}

#[test]
fn a_filter_that_leaves_nothing_can_be_cleared() {
    let mut h = compared("compare-filter");
    let session = session(&h);
    let scope = session.focus().scope;
    session.apply([Request::Filter(scope, CompareFilter::Parts.into())]);
    settle(&mut h);
    assert_eq!(shown(&h), PARTS);
    let field = |h: &App| {
        // The field of the revision has a name, the filter has none
        let fields = h.get_all_by_role(egui::accesskit::Role::TextInput);
        let mut fields = fields.filter(|f| f.accesskit_node().label().as_deref() != Some(FIELD));
        fields.next().unwrap().rect().center()
    };
    let at = field(&h);
    click_at(&mut h, at);
    h.event(egui::Event::Text("no such text".to_owned()));
    settle(&mut h);
    h.get_by_label("No change matches the filters");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    assert_eq!(shown(&h).len(), CHANGES);
}

#[test]
fn the_same_design_has_no_changes() {
    let mut h = app(options(vec![schematic(DESIGN)], view));
    compare_with(
        &mut h,
        Revision::Path(copy(DESIGN, "compare-same", SENSORS_OFF)),
    );
    h.get_by_label(&format!("Nothing changed since {DESIGN}.kicad_sch"));
}

#[test]
fn without_a_revision_the_page_asks_for_one() {
    let mut h = page(schematic(DESIGN));
    h.get_by_label(&format!("Compare {DESIGN} with another revision"));
    h.get_by_label("Choose on the page what the design is compared with.");
    h.snapshot("compare_no_revision");
    // How many is not known, which is not 0: the group takes a click
    click_group(&mut h, "BOM lines");
    h.get_by_label("Clear the page's filter: BOM lines");

    h.get_by_label("Compare with the last commit").click();
    settle(&mut h);
    assert_eq!(older(&h), Some(Revision::Git("HEAD".to_owned())));
}

#[test]
fn a_revision_that_cannot_be_read_says_why_and_has_no_counts() {
    let mut h = page(schematic(DESIGN));
    type_revision(&mut h, "no-such-revision");
    let revision = Revision::Git("no-such-revision".to_owned());
    assert_eq!(older(&h), Some(revision.clone()));
    h.get_by_label(&format!("{DESIGN} cannot be compared with {revision}"));
    let session = session(&h);
    let selection = session.workspace().select(&session.focus().scope);
    let answer = CompareQuery { old: revision }.run(&selection);
    let why = answer.unwrap().unwrap_err().to_string();
    h.get_by_label(&why);
    assert!(!is_there(&h, "0 of 0"));
    click_group(&mut h, "BOM lines");
    h.get_by_label("Clear the page's filter: BOM lines");

    h.get_by_label("Try again").click();
    settle(&mut h);
    h.get_by_label(&why);
    type_revision(&mut h, "");
    assert_eq!(older(&h), None);
}

#[test]
fn a_whole_path_in_the_field_is_another_design() {
    let mut h = app(options(vec![changed("compare-path")], view));
    let old = schematic(DESIGN);
    type_revision(&mut h, old.to_str().unwrap());
    assert_eq!(older(&h), Some(Revision::Path(old)));
    assert_eq!(shown(&h).len(), CHANGES);
    h.get_by_label(&format!("Stop comparing with {DESIGN}.kicad_sch"))
        .click();
    settle(&mut h);
    assert_eq!(older(&h), None);
}

#[test]
fn nothing_open_says_so_and_turns_the_choice_off() {
    let h = app(options(Vec::new(), view));
    h.get_by_label("No project is open");
    for control in [FIELD, "Last commit", "File…", "Folder…", "Read again"] {
        let node = h.get_by_label(control);
        assert!(node.accesskit_node().is_disabled(), "{control}");
    }
}

#[test]
fn read_again_notices_that_the_older_file_changed() {
    let mut h = app(options(vec![schematic(DESIGN)], view));
    let old = copy(DESIGN, "compare-again", SENSORS_OFF);
    compare_with(&mut h, Revision::Path(old.clone()));
    let nothing = format!("Nothing changed since {DESIGN}.kicad_sch");
    h.get_by_label(&nothing);

    std::fs::copy(changed("compare-again-from"), old).unwrap();
    h.get_by_label("Read again").click();
    // The click starts the load that `settle` waits for
    h.run_steps(2);
    settle(&mut h);
    assert!(!is_there(&h, &nothing));
    // The pin goes the other way here, to the net that the open design has
    assert!(name_cell(&h, "/B_SDA").is_some());
    h.get_by_label("1 pin: R4.2, /C_SDA is gone");
    assert_eq!(shown(&h), ["R2", "4.7k", "10k"]);
}

#[test]
fn each_project_keeps_its_own_revision() {
    let paths = vec![changed("compare-each"), schematic("rail-1_unpowered_pins")];
    let mut h = app(options(paths, view));
    let session = session(&h);
    let names: Vec<_> = session
        .workspace()
        .projects()
        .into_iter()
        .map(|p| p.name)
        .collect();
    let to = |h: &mut App, at: usize| {
        session.apply([Request::Scope(Scope::System(names[at].clone()))]);
        settle(h);
    };
    to(&mut h, 0);
    compare_with(&mut h, Revision::Path(schematic(DESIGN)));
    assert_eq!(shown(&h).len(), CHANGES);
    to(&mut h, 1);
    assert_eq!(older(&h), None);
    h.get_by_label(&format!("Compare {} with another revision", names[1]));
    to(&mut h, 0);
    assert_eq!(shown(&h).len(), CHANGES);
}

#[test]
fn all_projects_at_once_ask_for_one() {
    let mut h = app(options(vec![schematic(DESIGN)], view));
    session(&h).apply([Request::Scope(Scope::Workspace)]);
    settle(&mut h);
    h.get_by_label("Choose one project");
    assert!(h.get_by_label(FIELD).accesskit_node().is_disabled());
}

#[test]
fn new_findings_come_first_and_by_severity() {
    let h = compared("compare-findings");
    let old = Revision::Path(schematic(DESIGN));
    let found = findings_since(&h, old.clone());
    let place = |change, check: &str| {
        let mut rows = found.rows.iter();
        rows.position(|row| (row.change, row.name.as_str()) == (change, check))
    };
    // By hand: the bus lost the pull-up of one line, and the new label stands alone
    let bus = place(RowChange::Added, "I2C-1").unwrap();
    let label = place(RowChange::Added, "WIRE-1").unwrap();
    assert_eq!(found.rows[bus].severity, Some(Severity::Error));
    assert_eq!(found.rows[label].severity, Some(Severity::Warning));
    assert_eq!(found.rows[label].before, Vec::<String>::new());
    assert!(found.rows[label].now[0].contains("/C_SDA"));
    let order = found.rows.iter().map(|row| (row.change, row.severity));
    assert!(order.is_sorted(), "{:?}", found.rows);

    // The other way round the same findings are gone
    let mut back = app(options(vec![schematic(DESIGN)], view));
    let newer = Revision::Path(changed("compare-findings-newer"));
    compare_with(&mut back, newer.clone());
    let back = findings_since(&back, newer);
    let messages = |found: &FindingRows, of: RowChange| -> BTreeSet<String> {
        let rows = found.rows.iter().filter(|row| row.change == of);
        rows.flat_map(|row| row.before.iter().chain(&row.now).cloned())
            .collect()
    };
    for (one, other) in [
        (RowChange::Added, RowChange::Removed),
        (RowChange::Removed, RowChange::Added),
    ] {
        assert_eq!(messages(&found, one), messages(&back, other), "{one:?}");
    }
    assert_eq!(found.same, back.same);
}

#[test]
fn a_click_on_a_finding_selects_all_it_is_about() {
    let mut h = compared("compare-findings-select");
    let found = findings_since(&h, Revision::Path(schematic(DESIGN)));
    let row = found.rows.iter().find(|row| row.name == "WIRE-1").unwrap();
    let items: BTreeSet<String> = {
        let members = &row.found.as_ref().unwrap().members;
        members.iter().map(ToString::to_string).collect()
    };
    // The net and its pin
    assert_eq!(items.len(), 2, "{items:?}");
    let selected = |h: &App| -> BTreeSet<String> {
        let selection = session(h).focus().selection;
        selection.iter().map(ToString::to_string).collect()
    };
    name_cell(&h, "WIRE-1").unwrap().click();
    settle(&mut h);
    assert_eq!(selected(&h), items);

    // A click on the message, beside the name, does the same
    session(&h).apply([Request::Select(Vec::new())]);
    settle(&mut h);
    assert_eq!(selected(&h), BTreeSet::new());
    let at = h.get_by_label(&row.now[0]).rect().center();
    click_at(&mut h, at);
    assert_eq!(selected(&h), items);
}

#[test]
fn a_waiver_alone_is_told_as_one() {
    let waived = copy(DESIGN, "compare-waived", &sensors_off_and(WAIVER));
    let old = Revision::Path(schematic(DESIGN));
    let mut h = app(options(vec![waived.clone()], view));
    compare_with(&mut h, old.clone());
    let now_waived = findings_since(&h, old);
    let rows: Vec<_> = now_waived.rows.iter().collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (rows[0].name.as_str(), rows[0].change),
        ("I2C-11", RowChange::Removed)
    );
    h.get_by_label("waived now, still found");

    let mut h = app(options(vec![schematic(DESIGN)], view));
    let old = Revision::Path(waived);
    compare_with(&mut h, old.clone());
    let rows = findings_since(&h, old).rows;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (rows[0].name.as_str(), rows[0].change),
        ("I2C-11", RowChange::Added)
    );
    h.get_by_label("no longer waived, found before too");
}

#[test]
fn findings_that_cannot_be_compared_do_not_hold_up_the_rest() {
    let mut h = page(changed("compare-findings-failed"));
    // The project file of the older design does not read: its nets do not need it, its check does
    let old = copy(DESIGN, "compare-findings-failed-old", "[");
    compare_with(&mut h, Revision::Path(old.clone()));
    assert_eq!(shown(&h).len(), CHANGES);
    h.get_by_label("Fold Findings: not known");
    h.get_by_label(&format!("{CHANGES} of {CHANGES}"));
    let session = session(&h);
    let selection = session.workspace().select(&session.focus().scope);
    let query = CompareFindingsQuery {
        old: Revision::Path(old),
    };
    let why = query.run(&selection).unwrap().unwrap_err();
    h.get_by_label_contains(&format!("The findings cannot be compared. {why}"));
}

#[test]
fn the_findings_group_of_the_panel_shows_only_them() {
    let mut h = page(changed("compare-findings-panel"));
    compare_with(&mut h, Revision::Path(schematic(DESIGN)));
    let total = total(&h);
    click_group(&mut h, "Findings");
    assert_eq!(shown(&h), Vec::<&str>::new());
    assert!(name_cell(&h, "WIRE-1").is_some());
    h.get_by_label(&format!("{} of {total}", total - CHANGES));
    click_group(&mut h, "Findings");
    assert_eq!(shown(&h).len(), CHANGES);
}

#[test]
fn a_change_on_a_linked_board_stands_under_its_name() {
    let mut h = app(options(vec![sensor_changed("compare-linked")], view));
    compare_with(&mut h, Revision::Path(schematic(LINKED)));
    h.get_by_label("sensor");
    h.get_by_label("Fold Parts of sensor: 1");
    h.get_by_label("Fold BOM lines of sensor: 2");
    // The project's own board has no change, and says so
    let same = h.get_by_label("no net, part or BOM line changed").rect();
    // The open tab has the board's name too
    let is_in_its_row = h
        .query_all_by_label("i2c-1_pull_ups_on_linked_board")
        .any(|node| same.y_range().contains(node.rect().center().y));
    assert!(is_in_its_row, "the board's name stands beside");
    assert!(!is_there(
        &h,
        "Fold Parts of i2c-1_pull_ups_on_linked_board: 1"
    ));

    name_cell(&h, "R1").unwrap().click();
    settle(&mut h);
    let selection = session(&h).focus().selection;
    let selected: Vec<String> = selection.iter().map(ToString::to_string).collect();
    // Both boards have an R1
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].contains("sensor"), "{selected:?}");
}

#[test]
fn linked_boards_that_are_the_same_have_no_changes() {
    let path = copy(LINKED, "compare-linked-same", "");
    let mut h = app(options(vec![path], view));
    compare_with(&mut h, Revision::Path(schematic(LINKED)));
    h.get_by_label("Nothing changed since i2c-1_pull_ups_on_linked_board.kicad_sch");
}

#[test]
fn a_board_linked_since_the_older_revision_is_named() {
    let mut h = app(options(vec![schematic(LINKED)], view));
    // The same drawing without its project file links nothing
    let old = copy(LINKED, "compare-linked-new", "");
    std::fs::remove_file(old.with_extension("berc.toml")).unwrap();
    compare_with(&mut h, Revision::Path(old));
    h.get_by_label_contains("sensor is a new linked board: the older revision does not have it.");
}

/// Types into the field without Enter
fn draft_revision(h: &mut App) {
    h.get_by_label(FIELD).focus();
    h.run();
    h.get_by_label(FIELD).type_text("draft");
    h.run();
}

#[test]
fn the_chip_clears_also_with_a_text_typed_in_the_field() {
    let mut h = compared("compare-draft-chip");
    draft_revision(&mut h);
    h.get_by_label(&format!("Stop comparing with {DESIGN}.kicad_sch"))
        .click();
    settle(&mut h);
    assert_eq!(older(&h), None);
}

#[test]
fn a_text_typed_before_another_tab_came_is_not_a_revision() {
    let paths = vec![
        changed("compare-draft-tab"),
        schematic("rail-1_unpowered_pins"),
    ];
    let mut h = app(options(paths, view));
    let session = session(&h);
    let projects = session.workspace().projects();
    let to = |h: &mut App, at: usize| {
        session.apply([Request::Scope(Scope::System(projects[at].name.clone()))]);
        settle(h);
    };
    to(&mut h, 0);
    let old = Revision::Path(schematic(DESIGN));
    compare_with(&mut h, old.clone());
    draft_revision(&mut h);
    to(&mut h, 1);
    assert_eq!(older(&h), None);
    to(&mut h, 0);
    assert_eq!(older(&h), Some(old));
}

#[test]
fn a_view_can_show_a_project_of_its_own() {
    let mut h = app(options(vec![schematic(DESIGN)], view));
    session(&h).apply([Request::Scope(Scope::Workspace)]);
    settle(&mut h);
    let mut boxes = h.get_all_by_role(egui::accesskit::Role::ComboBox);
    let picker = boxes.find(|b| b.accesskit_node().value().as_deref() == Some("Project in front"));
    picker.unwrap().click();
    drop(boxes);
    settle(&mut h);
    h.get_by_label(&format!("{DESIGN} with linked boards"))
        .click();
    settle(&mut h);
    h.get_by_label(&format!("Compare {DESIGN} with another revision"));
}
