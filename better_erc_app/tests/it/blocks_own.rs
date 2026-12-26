//! The controls of the Blocks page that name, change, hide and delete a block of the project file (VIEW-62).

use crate::support::{app, copy_with, options, painted, settle, settle_until};
use better_erc::checks::project_file::blocks::{BlockDef, BlockKind};
use better_erc::workspace::query::{BlockDiagram, BlockOptions};
use better_erc::workspace::{ItemRef, Snapshot};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::Request;
use better_erc_app::views::BlocksView;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use ve_app::Layout;
use ve_theme::icons::ph;

/// Four sheets with a bus between them
const SHEETS: &str = "wire-16_bus_members/wire-16_bus_members";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const LINK: &str = "[internals.sensor]\nschematic = \"boards/sensor.kicad_sch\"\n";

const NAME: &str = "Name the selection…";
const NAME_FIELD: &str = "Name of the block";
const TEXT_FIELD: &str = "What the block does";

const TWO: &str = "\
# the log
[blocks.Storage]
text = \"Keeps the log\" # for a week
sheets = [\"/Memory/\"]

[blocks.Bus]
[blocks.Bus.parts.R1]
";

type App = Harness<'static, BetterErcApp>;

/// The page with its panel
fn open(path: PathBuf) -> App {
    let view = || Layout::tabs_of(vec![Box::<BlocksView>::default()]);
    let mut options = options(vec![path], view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.state().session().apply([Request::ShowPage(Page::Blocks)]);
    settle(&mut h);
    h
}

/// The page on a copy of the four sheets with this project file, and the file
fn sheets(test: &str, text: &str) -> (App, PathBuf) {
    let (path, file) = copy_with(SHEETS, &format!("blocks-own-{test}"), text);
    (open(path), file)
}

fn snapshot(h: &App) -> Arc<Snapshot> {
    let workspace = h.state().session().workspace();
    workspace.snapshot(&workspace.projects()[0].name).unwrap()
}

/// The blocks of the project file as the last load read it
fn blocks(h: &App) -> BTreeMap<String, BlockDef> {
    let snapshot = snapshot(h);
    let file = snapshot.project_file.as_ref();
    file.map(|f| f.config.blocks.clone()).unwrap_or_default()
}

fn diagram(h: &App) -> BlockDiagram {
    let session = h.state().session();
    let on = session.workspace().select(&session.focus().scope);
    on.blocks(&BlockOptions::default()).remove(0)
}

/// Selects the block with this title, as a click on it does, or the part with this name
fn select(h: &mut App, names: &[&str]) {
    let diagram = diagram(h);
    let item = |name: &&str| -> ItemRef {
        let block = diagram.blocks.iter().find(|b| b.title == *name);
        let sheet = block.and_then(|b| b.sheet.as_ref());
        let parts = diagram.blocks.iter().flat_map(|b| &b.parts);
        let left = diagram.leftovers.iter().map(|l| &l.part);
        let part = || parts.chain(left).find(|p| p.name == *name);
        sheet.or_else(part).expect("a block or part").item.clone()
    };
    let items = names.iter().map(item).collect();
    h.state().session().apply([Request::Select(items)]);
    settle(h);
}

/// Clicks wherever the panel is scrolled to
fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click_accesskit();
    settle(h);
}

/// Sets a field to `text`, whatever it has
fn enter(h: &mut App, field: &str, text: &str) {
    h.get_by_label(field).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label(field).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    settle(h);
}

fn is_off(h: &App, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn a_selected_block_is_named_in_a_new_project_file() {
    let (mut h, file) = sheets("new", "");
    assert!(is_off(&h, NAME));
    select(&mut h, &["Memory"]);
    click(&mut h, NAME);
    h.get_by_label("The block needs a name");
    assert!(is_off(&h, "Save"));
    enter(&mut h, NAME_FIELD, "Storage");
    enter(&mut h, TEXT_FIELD, "Keeps the log");
    click(&mut h, "Kind: Memories");
    assert!(!file.exists());
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| blocks(h).contains_key("Storage"));
    let expected = BlockDef {
        kind: Some(BlockKind::Memory),
        text: Some("Keeps the log".to_owned()),
        sheets: ["/Memory/".to_owned()].into(),
        ..BlockDef::default()
    };
    assert_eq!(blocks(&h)["Storage"], expected);
    let own = diagram(&h)
        .blocks
        .into_iter()
        .find(|b| b.title == "Storage");
    assert_eq!(own.unwrap().own_name.as_deref(), Some("Storage"));
}

#[test]
fn selected_parts_are_recorded_with_their_value_and_footprint() {
    let (mut h, _) = sheets("parts", "");
    select(&mut h, &["R21", "R1"]);
    click(&mut h, NAME);
    enter(&mut h, NAME_FIELD, "Bus");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| blocks(h).contains_key("Bus"));
    let block = blocks(&h).remove("Bus").unwrap();
    assert_eq!(block.parts.keys().collect::<Vec<_>>(), ["R1", "R21"]);
    let snapshot = snapshot(&h);
    let board = &snapshot.design.boards[0];
    for (name, seen) in &block.parts {
        let part = board.part(board.part_by_designator(name).unwrap());
        let now = |field: &str| part.field(field).filter(|v| !v.is_empty());
        assert!(seen.value.is_some());
        assert_eq!(seen.value.as_deref(), now("Value"));
        assert_eq!(seen.footprint.as_deref(), now("Footprint"));
    }
}

#[test]
fn a_taken_name_and_a_part_of_another_block_are_told_before_the_write() {
    let (mut h, file) = sheets("taken", TWO);
    select(&mut h, &["R1", "R2"]);
    click(&mut h, NAME);
    enter(&mut h, NAME_FIELD, "Storage");
    h.get_by_label("The project file has a block Storage already");
    let taken = "R1 is in the block Bus already: take it out there first";
    h.get_by_label(taken);
    assert!(is_off(&h, "Save"));
    enter(&mut h, NAME_FIELD, "Pull-ups");
    assert!(is_off(&h, "Save"), "R1 is still in two blocks");
    click(&mut h, "Take R1 out");
    assert!(h.query_by_label(taken).is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), TWO);
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| blocks(h).contains_key("Pull-ups"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(TWO), "{text}");
    let parts = &blocks(&h)["Pull-ups"].parts;
    assert_eq!(parts.keys().collect::<Vec<_>>(), ["R2"]);
}

#[test]
fn a_block_is_renamed_and_keeps_all_it_says() {
    let (mut h, file) = sheets("rename", TWO);
    click(&mut h, "Edit Storage…");
    assert!(is_off(&h, "Save"), "nothing is changed");
    enter(&mut h, NAME_FIELD, "Log");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| blocks(h).contains_key("Log"));
    let expected = TWO.replace("[blocks.Storage]", "[blocks.Log]");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), expected);
}

#[test]
fn a_block_takes_the_selection_and_gives_it_back() {
    let (mut h, file) = sheets("selection", TWO);
    let (add, take) = ("Add the selection to Bus", "Take the selection out of Bus");
    assert!(is_off(&h, add) && is_off(&h, take));
    select(&mut h, &["R2", "R3"]);
    assert!(is_off(&h, take), "the block has none of them");
    click(&mut h, add);
    settle_until(&mut h, "the reload", |h| blocks(h)["Bus"].parts.len() == 3);
    assert!(blocks(&h)["Bus"].parts["R2"].value.is_some());
    assert!(is_off(&h, add), "it has them now");
    click(&mut h, take);
    settle_until(&mut h, "the reload", |h| blocks(h)["Bus"].parts.len() == 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), TWO);
    select(&mut h, &["R1"]);
    assert!(is_off(&h, take), "nothing would be left");
    assert!(is_off(&h, "Add the selection to Storage"), "R1 is in Bus");
}

#[test]
fn a_block_is_hidden_and_shown_again() {
    let (mut h, file) = sheets("hide", TWO);
    let is_shown = |h: &App| diagram(h).blocks.iter().any(|b| b.title == "Storage");
    assert!(is_shown(&h));
    click(&mut h, "Hide Storage");
    settle_until(&mut h, "the reload", |h| blocks(h)["Storage"].hide);
    assert!(!is_shown(&h));
    assert_eq!(blocks(&h)["Storage"].text.as_deref(), Some("Keeps the log"));
    // The row of a hidden block selects its parts still
    click(&mut h, "Storage");
    assert_eq!(h.state().session().focus().selection.len(), 2);
    click(&mut h, "Show Storage");
    settle_until(&mut h, "the reload", |h| !blocks(h)["Storage"].hide);
    assert!(is_shown(&h));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), TWO);
}

#[test]
fn a_block_is_deleted_after_a_question() {
    let (mut h, file) = sheets("delete", TWO);
    click(&mut h, "Edit Storage…");
    click(&mut h, "Delete…");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), TWO);
    click(&mut h, "Delete block");
    settle_until(&mut h, "the reload", |h| !blocks(h).contains_key("Storage"));
    assert!(blocks(&h).contains_key("Bus"));
    assert!(diagram(&h).blocks.iter().any(|b| b.title == "Memory"));
}

#[test]
fn a_part_that_is_another_one_is_kept_with_its_value_of_now() {
    let text = "[blocks.Bus.parts.R1]\nvalue = \"another one\"\n";
    let (mut h, _) = sheets("keep", text);
    click(&mut h, "Edit Bus…");
    // The dialog says it at the part; the panel's note on the same part starts with its block
    let in_dialog = h.get_all_by_label_contains("not \"another one\"");
    let labels: Vec<String> = in_dialog
        .filter_map(|n| n.accesskit_node().value())
        .collect();
    assert!(
        labels.iter().any(|l| l.starts_with("now ")) && labels.len() == 2,
        "{labels:?}"
    );
    click(&mut h, "Keep R1");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| {
        blocks(h)["Bus"].parts["R1"].value.as_deref() != Some("another one")
    });
    assert_eq!(diagram(&h).notes, Vec::<String>::new());
}

#[test]
fn a_block_that_changed_in_the_file_is_not_written_over() {
    let (mut h, file) = sheets("stale", TWO);
    click(&mut h, "Edit Storage…");
    let newer = TWO.replace("Keeps the log", "Keeps two logs");
    std::fs::write(&file, &newer).unwrap();
    let project = snapshot(&h).project.clone();
    h.state().session().apply([Request::Reload(project)]);
    let says = "The project file says something else of Storage now: cancel, and edit it again";
    settle_until(&mut h, "the reason", |h| h.query_by_label(says).is_some());
    assert!(is_off(&h, "Save") && is_off(&h, "Delete…"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}

#[test]
fn a_block_of_a_linked_board_is_changed_in_the_hosts_file() {
    let (path, file) = copy_with(LINKED, "blocks-own-linked", LINK);
    let sensor = path.parent().unwrap().join("boards/sensor.berc.toml");
    let of_sensor = "[blocks.Expander]\ntext = \"Reads the buttons\"\n[blocks.Expander.parts.U1]\n";
    std::fs::write(&sensor, of_sensor).unwrap();
    let mut h = open(path);
    click(&mut h, "Edit sensor/Expander…");
    assert!(is_off(&h, NAME_FIELD), "the name says what it stands for");
    enter(&mut h, TEXT_FIELD, "Buttons");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| !blocks(h).is_empty());
    let block = blocks(&h).remove("sensor/Expander").unwrap();
    assert_eq!(block.text.as_deref(), Some("Buttons"));
    assert_eq!(block.parts.keys().collect::<Vec<_>>(), ["sensor/U1"]);
    assert_eq!(std::fs::read_to_string(&sensor).unwrap(), of_sensor);
    // Without the entry of the host the linked board's own is back
    click(&mut h, "Edit sensor/Expander…");
    click(&mut h, "Delete…");
    click(&mut h, "Delete block");
    settle_until(&mut h, "the reload", |h| blocks(h).is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), LINK);
    let mut own = diagram(&h).blocks.into_iter();
    let own = own.find(|b| b.own_name.as_deref() == Some("sensor/Expander"));
    assert_eq!(own.unwrap().text.as_deref(), Some("Reads the buttons"));
}

/// The part that the project's file names is not written a second time
#[test]
fn a_block_of_a_linked_board_is_hidden_without_the_parts_of_other_blocks() {
    let host =
        format!("{LINK}[blocks.Reader.parts.\"sensor/U1\"]\n[blocks.Reader.parts.\"sensor/R2\"]\n");
    let (path, _) = copy_with(LINKED, "blocks-own-shared", &host);
    let sensor = path.parent().unwrap().join("boards/sensor.berc.toml");
    let of_sensor =
        "[blocks.Expander.parts.U1]\n[blocks.Expander.parts.R1]\n[blocks.One.parts.R2]\n";
    std::fs::write(&sensor, of_sensor).unwrap();
    let mut h = open(path);
    assert!(is_off(&h, "Hide sensor/One"), "it holds nothing");
    click(&mut h, "Hide sensor/Expander");
    settle_until(&mut h, "the reload", |h| blocks(h).len() == 2);
    let block = blocks(&h).remove("sensor/Expander").unwrap();
    assert!(block.hide);
    assert_eq!(block.parts.keys().collect::<Vec<_>>(), ["sensor/R1"]);
}

/// Without Enter, which would set the text first
#[test]
fn one_click_on_save_takes_the_text_that_is_being_typed() {
    let (mut h, _) = sheets("typed", TWO);
    click(&mut h, "Edit Storage…");
    h.get_by_label(TEXT_FIELD).focus();
    h.run();
    h.get_by_label(TEXT_FIELD).type_text("!");
    h.run();
    h.get_by_label("Save").click();
    settle_until(&mut h, "the reload", |h| {
        blocks(h)["Storage"].text.as_deref() == Some("Keeps the log!")
    });
    assert_eq!(h.query_all_by_label("Save").count(), 0);
}

#[test]
fn a_typed_name_that_is_taken_is_not_saved() {
    let (mut h, file) = sheets("typed-taken", TWO);
    click(&mut h, "Edit Storage…");
    h.get_by_label(NAME_FIELD).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label(NAME_FIELD).type_text("Bus");
    h.run();
    h.get_by_label("Save").click();
    settle(&mut h);
    h.get_by_label("The project file has a block Bus already");
    assert!(is_off(&h, "Save"));
    assert_eq!(std::fs::read_to_string(file).unwrap(), TWO);
}

/// A block without a kind of its own has the icon of the kind that its parts give it
#[test]
fn a_named_block_has_the_icon_that_its_parts_give_it() {
    const DESIGN: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
    let controllers = |test: &str, text: &str| {
        let (path, _) = copy_with(DESIGN, &format!("blocks-own-{test}"), text);
        let icons = painted(&open(path)).into_iter();
        icons.filter(|t| t.text() == ph::CPU).count()
    };
    let without = controllers("icon-none", "");
    let with = controllers("icon", "[blocks.Brain.parts.U2]\n");
    assert_eq!(with, without + 1);
}
