//! The inspector on test schematics: each kind of item, linked boards and several items at once.

use crate::support::{app, copy_with, options, painted, schematic, settle, settle_until};
use better_erc::workspace::states::SwitchKey;
use better_erc::workspace::{Item, ItemRef, Nth};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{Request, StateChange};
use better_erc_app::views::{CircuitView, PartsView};
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};
use ve_app::Layout;

const DESIGN: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

fn parts_view() -> Layout {
    Layout::tabs_of(vec![Box::<PartsView>::default()])
}

/// High enough for the whole picture of a chip
const HIGH: egui::Vec2 = egui::vec2(1300.0, 1300.0);

fn open(design: &str) -> Harness<'static, BetterErcApp> {
    open_path(schematic(design))
}

fn open_path(path: PathBuf) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![path], parts_view);
    options.shell = options.shell.slot_panels(false, true);
    app(options)
}

/// An item of the first project, on the board called `board` or else its first one
fn item(h: &Harness<'static, BetterErcApp>, board: Option<&str>, item: Item) -> ItemRef {
    let workspace = h.state().session().workspace();
    let project = workspace.projects()[0].name.clone();
    let snapshot = workspace.snapshot(&project).unwrap();
    let board = board.unwrap_or(&snapshot.design.boards[0].name);
    ItemRef {
        project,
        board: Nth::first(board),
        item,
    }
}

fn part(name: &str) -> Item {
    Item::Part(Nth::first(name))
}

fn select(h: &mut Harness<'static, BetterErcApp>, items: Vec<ItemRef>) {
    h.state().session().apply([Request::Select(items)]);
    settle(h);
}

#[test]
fn a_part_shows_its_facts_pins_and_findings() {
    let mut h = open(DESIGN);
    h.get_by_label("U5").click();
    settle(&mut h);
    h.get_by_label("Pins (6)");
    // Its part file has no circuit: one line says so, without what only a writer of part files needs
    h.get_by_label("The circuit inside is not known.");
    assert!(h.query_by_label_contains("part.circuit").is_none());
    h.snapshot("inspector_part");
    // The hover text says where one would be
    h.get_by_label("The circuit inside is not known.").hover();
    settle(&mut h);
    h.get_by_label_contains("[part.circuit]");
}

#[test]
fn a_chip_shows_the_picture_of_its_circuit_and_why_a_way_is_open() {
    let mut h = open("bkf-10_translator_pull_ups");
    h.set_size(HIGH);
    let chip = item(&h, None, part("U2"));
    let project = chip.project.clone();
    select(&mut h, vec![chip]);
    // Two channels, each of a transistor and two pull-ups
    h.get_by_label("Ways inside (6)");
    h.get_by_label("Circuit inside TXS0102");
    assert_eq!(h.query_all_by_label("conducts").count(), 6);
    assert!(h.query_all_by_label_contains("SCES640L p. 16").count() >= 2);
    h.snapshot("inspector_circuit");

    // The repeat opens and closes
    h.get_by_label("2 channels, drawn once").click_accesskit();
    settle(&mut h);
    h.get_by_label("2 channels, each drawn").click_accesskit();
    settle(&mut h);
    h.get_by_label("2 channels, drawn once");
    // As wide as the panel, with its text at the size of small text everywhere: no smaller to fit it in
    let picture = h.get_by_label("Circuit inside TXS0102").rect();
    assert!(picture.height() > 1.5 * picture.width(), "{picture:?}");

    let off = StateChange::Named("Off".to_owned());
    h.state().session().apply([Request::State(project, off)]);
    settle(&mut h);
    assert!(h.query_by_label("conducts").is_none());
    let why = h.query_all_by_label_contains("VCCA has no supply");
    assert!(why.count() >= 2, "a channel needs both supplies");
}

/// The design with a chip of eight switches: five are on and three are off
fn eight_channels() -> Harness<'static, BetterErcApp> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/channels");
    let mut h = open_path(dir.join("channels.kicad_sch"));
    h.set_size(HIGH);
    let chip = item(&h, None, part("U1"));
    select(&mut h, vec![chip]);
    h
}

#[test]
fn a_chip_with_many_channels_has_each_state_drawn_once() {
    let mut h = eight_channels();
    h.get_by_label("Circuit inside OCTSW8");
    h.get_by_label("8 channels, drawn once for each state");
    h.snapshot("inspector_circuit_channels");
    h.get_by_label("8 channels, drawn once for each state")
        .click_accesskit();
    settle(&mut h);
    h.get_by_label("8 channels, each drawn");
    h.snapshot("inspector_circuit_channels_open");
}

#[test]
fn a_circuit_too_high_for_its_tile_starts_at_the_top_with_its_names_readable() {
    let mut h = eight_channels();
    h.get_by_label("Open large").click();
    settle(&mut h);
    let folded = "8 channels, drawn once for each state";
    let left = |n: &egui_kittest::Node<'_>| n.rect().left();
    let in_tile = h
        .get_all_by_label(folded)
        .min_by(|a, b| left(a).total_cmp(&left(b)));
    in_tile.unwrap().click_accesskit();
    settle(&mut h);
    // The inspector keeps its own
    h.get_by_label(folded);
    h.get_by_label("8 channels, each drawn");
    h.snapshot("circuit_tile_high");
}

#[test]
fn the_circuit_of_a_chip_opens_large_and_follows_the_state() {
    let mut h = open("bkf-10_translator_pull_ups");
    let chip = item(&h, None, part("U2"));
    let project = chip.project.clone();
    select(&mut h, vec![chip]);
    let pictures = |h: &Harness<'static, BetterErcApp>| {
        let all = h.query_all_by_label("Circuit inside TXS0102");
        let mut widths: Vec<f32> = all.map(|n| n.rect().width()).collect();
        widths.sort_by(f32::total_cmp);
        widths
    };
    let small = pictures(&h);
    assert_eq!(small.len(), 1);
    h.get_by_label("Open large").click();
    settle(&mut h);
    let both = pictures(&h);
    assert_eq!(both.len(), 2);
    assert!(both[1] > 1.5 * small[0], "{both:?}");
    h.snapshot("circuit_tile");
    // Again: the open tile comes forward, no second one
    h.get_by_label("Open large").click();
    settle(&mut h);
    assert_eq!(pictures(&h).len(), 2);

    let off = StateChange::Named("Off".to_owned());
    h.state().session().apply([Request::State(project, off)]);
    settle(&mut h);
    h.snapshot("circuit_tile_off");

    // A part without a circuit keeps the chip in the tile, another chip takes its place
    let connector = item(&h, None, part("J2"));
    select(&mut h, vec![connector]);
    assert_eq!(pictures(&h).len(), 1);
}

#[test]
fn a_circuit_tile_without_a_chip_says_what_to_select() {
    let layout = || Layout::tabs_of(vec![Box::<CircuitView>::default()]);
    let mut options = options(vec![schematic(DESIGN)], layout);
    options.shell = options.shell.slot_panels(false, true);
    let mut h = app(options);
    let none = "No chip with a known circuit";
    h.get_by_label_contains(none);
    // One without a circuit changes nothing
    let part = item(&h, None, part("U5"));
    select(&mut h, vec![part]);
    h.get_by_label_contains(none);
}

#[test]
fn a_rail_shows_its_voltage_and_what_states_it() {
    let mut h = open(DESIGN);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    select(&mut h, vec![rail]);
    h.get_by_label("net · rail");
    h.snapshot("inspector_net");
}

#[test]
fn a_pin_shows_its_net() {
    let mut h = open(DESIGN);
    let pin = Item::Pin {
        part: Nth::first("U4"),
        pin: Nth::first("1"),
    };
    let pin = item(&h, None, pin);
    select(&mut h, vec![pin]);
    h.get_by_label("U4.1");
    h.snapshot("inspector_pin");
}

#[test]
fn a_pin_of_an_mcu_shows_what_it_can_be_and_a_resistor_its_role() {
    let mut h = open(LINKED);
    let pin = Item::Pin {
        part: Nth::first("U1"),
        pin: Nth::first("18"),
    };
    let items = [pin, part("R1")].map(|i| item(&h, None, i));
    let [pin, resistor] = items;
    select(&mut h, vec![pin]);
    let can_be = h.query_all_by_label_contains("PA10 can be (").count();
    assert_eq!(can_be, 1);
    h.snapshot("inspector_mcu_pin");
    select(&mut h, vec![resistor]);
    h.get_by_label("Role");
    h.snapshot("inspector_resistor");
}

#[test]
fn a_board_shows_what_it_was_read_from() {
    let mut h = open(DESIGN);
    let board = item(&h, None, Item::Board);
    select(&mut h, vec![board]);
    h.get_by_label("Revision");
    h.snapshot("inspector_board");
}

#[test]
fn of_several_items_one_can_be_picked() {
    let mut h = open(DESIGN);
    let items = vec![item(&h, None, part("U5")), item(&h, None, part("U7"))];
    let picked = items[1].clone();
    select(&mut h, items);
    h.get_by_label("2 items selected");
    h.snapshot("inspector_several");
    let in_list = h.get_all_by_label("U7").max_by(|a, b| {
        let left = |n: &egui_kittest::Node<'_>| n.rect().left();
        left(a).total_cmp(&left(b))
    });
    in_list.unwrap().click();
    settle(&mut h);
    let selection = h.state().session().focus().selection;
    assert_eq!(selection.iter().collect::<Vec<_>>(), [&picked]);
}

#[test]
fn a_net_over_linked_boards_shows_once_with_its_members() {
    let mut h = open(LINKED);
    let workspace = h.state().session().workspace();
    let snapshot = workspace.snapshot(&workspace.projects()[0].name).unwrap();
    let host = &snapshot.design.boards[0];
    let net = host.nets.iter().find(|n| n.name.ends_with("SDA")).unwrap();
    let net = item(&h, None, Item::Net(Nth::first(&net.name)));
    select(&mut h, vec![net]);
    h.get_by_label("Runs over");
    h.snapshot("inspector_linked");
}

#[test]
fn an_item_the_design_lost_says_so() {
    let mut h = open(DESIGN);
    let gone = item(&h, None, part("U99"));
    select(&mut h, vec![gone]);
    h.get_by_label("The design has this item no more.");
}

#[test]
fn a_rail_that_is_off_says_why() {
    let mut h = open(DESIGN);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    let project = rail.project.clone();
    let off = StateChange::Toggle(SwitchKey::supply("+3V3_SENS"));
    h.state().session().apply([Request::State(project, off)]);
    select(&mut h, vec![rail]);
    h.get_by_label("U2.3");
    h.snapshot("inspector_off");
}

#[test]
fn every_statement_of_a_voltage_shows() {
    let mut h = open("rail-18_bluepill_regulator");
    let rail = item(&h, None, Item::Net(Nth::first("+3V3")));
    select(&mut h, vec![rail]);
    h.get_by_label("Stated voltages (2)");
    h.snapshot("inspector_stated");
}

const VOLTS_FIELD: &str = "Voltage of +3V3_SENS in the project file";

/// The app on a copy of the design with this project file, the rail selected
fn rail_of_copy(scratch: &str, project_file: &str) -> (Harness<'static, BetterErcApp>, PathBuf) {
    let (path, file) = copy_with(DESIGN, scratch, project_file);
    let mut h = open_path(path);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    select(&mut h, vec![rail]);
    (h, file)
}

/// Types a voltage in place of the one in the field
fn set_volts(h: &mut Harness<'static, BetterErcApp>, text: &str) {
    h.get_by_label(VOLTS_FIELD).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.run();
    if !text.is_empty() {
        h.get_by_label(VOLTS_FIELD).type_text(text);
    }
    h.run();
    h.key_press(Key::Enter);
    // Not `run`: the write and the reload it starts ask for frames until they end
    h.run_steps(2);
}

fn stated(h: &Harness<'static, BetterErcApp>) -> Option<String> {
    let workspace = h.state().session().workspace();
    let snapshot = workspace.snapshot(&workspace.projects()[0].name)?;
    let file = snapshot.project_file.as_ref()?;
    let facts = file.config.nets.get("+3V3_SENS")?;
    facts.voltage.map(|v| v.to_string())
}

#[test]
fn the_voltage_of_a_net_is_set_in_the_project_file_and_taken_back() {
    let (mut h, file) = rail_of_copy("inspector-set", "");
    set_volts(&mut h, "3.0");
    settle_until(&mut h, "the reload", |h| stated(h).is_some());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "[nets.\"+3V3_SENS\"]\nvoltage = 3.0\n"
    );
    assert!(h.query_all_by_label("3 V").count() > 0);
    h.snapshot("inspector_net_stated");
    set_volts(&mut h, "");
    settle_until(&mut h, "the reload", |h| stated(h).is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
}

#[test]
fn an_edit_of_a_file_that_changed_is_refused_with_the_reason() {
    let (mut h, file) = rail_of_copy("inspector-changed", "# old\n");
    std::fs::write(&file, "# new\n").unwrap();
    set_volts(&mut h, "3.0");
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# new\n");
}

#[test]
fn a_text_that_is_no_voltage_stays_in_the_field() {
    let (mut h, file) = rail_of_copy("inspector-wrong", "");
    set_volts(&mut h, "three");
    settle(&mut h);
    h.get_by_label_contains("\"three\" is not a number of volts");
    assert_eq!(
        h.get_by_label(VOLTS_FIELD).value().as_deref(),
        Some("three")
    );
    assert!(!file.exists());
}

#[test]
fn what_a_finding_leads_to_is_under_it_and_not_counted() {
    let mut h = open("i2c-11_device_off_on_live_bus");
    let net = item(&h, None, Item::Net(Nth::first("/A_SCL")));
    select(&mut h, vec![net]);
    // 1 + 2: TEST-5 is under DBG-18 and not in the numbers
    h.get_by_label_contains("Findings (3)");
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t.text() == "1 error, 2 suggestions"));
    h.get_by_label("leads to");
    h.get_by_label("TEST-5");
    // I2C-5 is about the devices of the bus
    h.get_by_label_contains("Also named in (1)");
    h.get_by_label("I2C-5");
}
