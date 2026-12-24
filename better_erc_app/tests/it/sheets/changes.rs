//! What changed since the revision chosen on the Compare page, on the sheet and in the tree (VIEW-56).

use super::{App, REPEATED, canvas, drawn, open, page, place, rest, texts};
use crate::support::{app, copy, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::diff::revision::Revision;
use better_erc_app::session::Request;
use better_erc_app::views::{CompareView, SheetsView};
use egui::{Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use paint_list::kurbo::Point;
use std::path::{Path, PathBuf};
use ve_app::Layout;

/// One sheet with labels at the pins and no wires
const BUS: &str = "i2c-11_device_off_on_live_bus";
const SWITCH: &str = "Changes";
/// The wire from the sheet pin IN of Clamp B to its label
const WIRE: &str = "(wire (pts (xy 203.2 106.68) (xy 190.5 106.68))";

/// Changes the text of a sheet file; each place is there `count` times
fn edit(path: &Path, edits: &[(&str, &str, usize)]) {
    let mut text = std::fs::read_to_string(path).unwrap();
    for (from, to, count) in edits {
        assert_eq!(text.matches(from).count(), *count, "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(path, text).unwrap();
}

/// Cuts the text from `from` to just before the next `to`
fn cut(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let start = text.find(from).unwrap();
    let end = start + from.len() + text[start + from.len()..].find(to).unwrap();
    std::fs::write(path, [&text[..start], &text[end..]].concat()).unwrap();
}

/// R2 with another value, and the label at pin 2 of R4 with another name
fn edited(scratch: &str) -> PathBuf {
    let path = copy(BUS, scratch, "");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 102.35 122.92 0)"#);
    let label = |l: &str| format!(r#"(label "{l}" (at 203.2 125.73 0)"#);
    let edits = [
        (&*value("4.7k"), &*value("10k"), 1),
        (&*label("B_SDA"), &*label("C_SDA"), 1),
    ];
    edit(&path, &edits);
    path
}

fn compare_with(h: &mut App, old: PathBuf) {
    let session = h.state().session().clone();
    let project = session.focus().scope.project().unwrap().clone();
    session.apply([Request::CompareWith(project, Some(Revision::Path(old)))]);
    settle(h);
}

/// The Sheets page with the design at `now`, compared with the one at `was`
fn compared(now: PathBuf, was: PathBuf) -> App {
    let mut h = page(now);
    compare_with(&mut h, was);
    h
}

/// The middle of a place in the drawing on the screen, millimetres
fn at(h: &App, x: f64, y: f64) -> Pos2 {
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    let p = Point::new(x * 1e6, y * 1e6);
    sight
        .rect_to_screen(paint_list::kurbo::Rect::from_points(p, p))
        .center()
}

/// Rests the pointer on a sheet of the tree. A tooltip that is still open may have the sheet's name too, so it closes
/// first.
fn rest_on_row(h: &mut App, sheet: &str) {
    h.remove_cursor();
    settle(h);
    let at = h.get_by_label(sheet).rect().center();
    rest(h, at);
}

#[track_caller]
fn assert_says(h: &App, lines: &[&str]) {
    let texts = texts(h);
    for line in lines {
        assert!(texts.iter().any(|t| t == line), "no {line:?} in {texts:?}");
    }
}

/// The texts that name a change
fn named(h: &App) -> Vec<String> {
    let kinds = ["New: ", "Changed: ", "Gone: "];
    let mut texts = texts(h);
    texts.retain(|t| kinds.iter().any(|k| t.starts_with(k)));
    texts
}

/// Whether a sheet of the tree says how many changes it has
fn has_count(h: &App) -> bool {
    texts(h).iter().any(|t| {
        let (number, rest) = t.split_once(' ').unwrap_or_default();
        rest.starts_with("change") && number.parse::<usize>().is_ok()
    })
}

fn is_off(h: &App) -> bool {
    let switch = h.get_by_label(SWITCH);
    switch.accesskit_node().is_disabled()
}

#[test]
fn a_value_and_a_net_are_marked_and_say_what_changed() {
    let mut h = compared(edited("sheets-changes-value"), schematic(BUS));
    assert!(!is_off(&h));
    assert!(drawn(&mut h, "changes") > 0);
    assert_says(&h, &["3 changes"]);

    let part = place(&h, BUS, (ItemKind::Field, "R2"));
    rest(&mut h, part);
    assert_says(&h, &["Changed: R2", "Value: 4.7k to 10k"]);
    let part = place(&h, BUS, (ItemKind::Field, "R4"));
    rest(&mut h, part);
    assert_says(&h, &["Changed: R4", "Pin 2: /B_SDA to /C_SDA"]);
    let label = place(&h, BUS, (ItemKind::Label, "/C_SDA"));
    rest(&mut h, label);
    assert_says(&h, &["Changed: label C_SDA", "Name: B_SDA to C_SDA"]);

    // One that is as it was
    let part = place(&h, BUS, (ItemKind::Field, "U4"));
    rest(&mut h, part);
    assert_says(&h, &["U4"]);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_part_with_a_changed_pin_is_named_all_over_its_symbol() {
    let path = copy(BUS, "sheets-changes-inside", "");
    let label = |l: &str| format!(r#"(label "{l}" (at 297.18 127 0)"#);
    edit(&path, &[(&label("A_SCL"), &label("A_SDA"), 1)]);
    let mut h = compared(path, schematic(BUS));
    // Far from pin 4 and from the texts of the part
    let inside = at(&h, 301.0, 120.65);
    rest(&mut h, inside);
    assert_says(&h, &["Changed: U5", "Pin 4: /A_SCL to /A_SDA"]);
    let beside = at(&h, 285.0, 120.0);
    rest(&mut h, beside);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_pin_that_only_one_library_symbol_has_is_told() {
    let without = copy(BUS, "sheets-changes-library-pin", "");
    let pin = r#"(pin input line (at -7.62 -10.16 0) (length 2.54) (name "ADDR""#;
    cut(&without, pin, "\n");
    for (now, was, line) in [
        (without.clone(), schematic(BUS), "Pin 6: gone, was on GND"),
        (schematic(BUS), without, "Pin 6: new, on GND"),
    ] {
        let mut h = compared(now, was);
        let part = place(&h, BUS, (ItemKind::Field, "U5"));
        rest(&mut h, part);
        assert_says(&h, &["Changed: U5", line]);
        let part = place(&h, BUS, (ItemKind::Field, "U4"));
        rest(&mut h, part);
        assert_eq!(named(&h), [""; 0]);
    }
}

/// Connectors with a mounting pin; that of J4 has a label
const SHELL: &str = "conn-16_floating_shell";

#[test]
fn a_mounting_pin_drawn_twice_on_another_net_is_told_at_both_places() {
    let with_net = |scratch: &str, net: &str| {
        let path = copy(SHELL, scratch, "");
        let label = |l: &str| format!(r#"(label "{l}" (at 214.38 27.46 0)"#);
        let pin = |y: &str| format!("(pin passive line (at -7.62 {y} 0) (length 1.27)");
        let texts = r#"(name "MountPin" (effects (font (size 1.27 1.27)))) (number "MP" (effects (font (size 1.27 1.27)))))"#;
        let first = format!("{} {texts}", pin("2.54"));
        let both = format!("{first}\n{} {texts}", pin("0"));
        edit(
            &path,
            &[(&label("SHELL_J4"), &label(net), 1), (&first, &both, 1)],
        );
        let second = format!(
            r#"(label "{net}" (at 214.38 30 0) (effects (font (size 1.27 1.27))) (uuid "68dd9701-0000-4000-8000-000000000099"))"#
        );
        add(&path, &second);
        path
    };
    let was = with_net("sheets-changes-shell-was", "SHELL_J4");
    let now = with_net("sheets-changes-shell-now", "S4");
    let mut h = compared(now, was);
    for y in [27.46, 30.0] {
        let pin = at(&h, 215.0, y);
        rest(&mut h, pin);
        let line = "Pin MP: /SHELL_J4 to /S4";
        assert_says(&h, &["Changed: J4", line]);
        assert_eq!(texts(&h).iter().filter(|t| *t == line).count(), 1);
    }
    // The mounting pin of J1 is on nothing in both
    let other = at(&h, 71.0, 30.0);
    rest(&mut h, other);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_number_on_two_nets_of_an_older_netlist_is_not_known() {
    let now = copy(SHELL, "sheets-changes-netlist", "");
    let was = now.with_file_name("older.net");
    let nets = [
        ("/S4", "1"),
        ("GND", "2"),
        ("/SHELL_A", "MP"),
        ("/SHELL_B", "MP"),
    ];
    let nets = nets.map(|(net, pin)| {
        format!(r#"(net (name "{net}") (node (ref "J4") (pin "{pin}") (pintype "passive")))"#)
    });
    let part = r#"(comp (ref "J4") (value "Conn_01x02_MountingPin") (sheetpath (names "/") (tstamps "/")) (tstamps "68dd9701-0000-4000-8000-000000000049"))"#;
    let sheet = r#"(sheet (number "1") (name "/") (tstamps "/"))"#;
    let netlist = format!(
        r#"(export (version "E") (design {sheet}) (components {part}) (nets {}))"#,
        nets.concat()
    );
    std::fs::write(&was, netlist).unwrap();
    let mut h = compared(now, was);
    let pin = at(&h, 215.0, 27.46);
    rest(&mut h, pin);
    let line = "Pin MP: change not known, it was on /SHELL_A and /SHELL_B";
    assert_says(&h, &["Changed: J4", line]);
    // The other pins are on the nets they were on
    let texts = texts(&h);
    let others = ["Pin 1:", "Pin 2:", "New: J4"];
    assert!(
        !texts
            .iter()
            .any(|t| others.iter().any(|o| t.starts_with(o))),
        "{texts:?}"
    );
}

#[test]
fn without_a_revision_nothing_is_marked_and_the_switch_says_why() {
    let mut h = page(schematic(BUS));
    assert!(is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
    let switch = h.get_by_label(SWITCH).rect().center();
    rest(&mut h, switch);
    let why = "No revision is chosen. Choose one on the Compare page to see here what changed since then.";
    assert_says(&h, &[why]);
    assert!(!has_count(&h), "{:?}", texts(&h));

    // The same design again has no changes either
    compare_with(&mut h, schematic(BUS));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
    assert!(!has_count(&h), "{:?}", texts(&h));
}

#[test]
fn the_switch_hides_the_marks_and_the_tree_keeps_the_count() {
    let mut h = compared(edited("sheets-changes-switch"), schematic(BUS));
    let sheet = drawn(&mut h, "sheet");
    h.get_by_label(SWITCH).click();
    settle(&mut h);
    let part = place(&h, BUS, (ItemKind::Field, "R2"));
    rest(&mut h, part);
    // The text is within reach of the pin, the smaller item
    assert_says(&h, &["R2.1", "3 changes"]);
    assert_eq!(named(&h), [""; 0]);

    h.get_by_label(SWITCH).click();
    settle(&mut h);
    rest(&mut h, part);
    assert_says(&h, &["Changed: R2"]);
    assert_eq!(drawn(&mut h, "sheet"), sheet, "the sheet itself stays");
}

#[test]
fn a_circuit_moved_with_its_connections_is_no_change() {
    let path = copy(BUS, "sheets-changes-moved", "");
    // R4 with its power symbol and its label
    edit(&path, &[("(at 203.2 1", "(at 215.9 1", 9)]);
    let mut h = compared(path, schematic(BUS));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
}

#[test]
fn a_part_that_is_gone_is_named_at_its_old_place_and_a_new_one_where_it_is() {
    let without = copy(BUS, "sheets-changes-part", "");
    let r4 = r#"	(symbol (lib_id "Device:R") (at 203.2 121.92 0)"#;
    cut(&without, r4, "	(symbol ");

    let mut h = compared(without.clone(), schematic(BUS));
    assert_says(&h, &["1 change"]);
    let old = at(&h, 203.2, 121.92);
    rest(&mut h, old);
    assert_eq!(named(&h), ["Gone: R4"]);

    let mut h = compared(schematic(BUS), without);
    assert_says(&h, &["1 change"]);
    let part = place(&h, BUS, (ItemKind::Field, "R4"));
    rest(&mut h, part);
    assert_eq!(named(&h), ["New: R4"]);
}

#[test]
fn a_wire_that_is_gone_is_marked_and_one_laid_another_way_is_not() {
    let without = copy(REPEATED, "sheets-changes-wire", "");
    cut(&without, WIRE, "(wire ");
    let mut h = compared(without, schematic(REPEATED));
    assert_says(&h, &["1 change"]);
    let middle = at(&h, 196.85, 106.68);
    rest(&mut h, middle);
    assert_eq!(named(&h), ["Gone: wire of /CL_B_IN"]);

    let around = copy(REPEATED, "sheets-changes-rerouted", "");
    let pieces = [
        "(wire (pts (xy 203.2 106.68) (xy 196.85 106.68)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 196.85 106.68) (xy 196.85 101.6)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 196.85 101.6) (xy 190.5 101.6)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 190.5 101.6) (xy 190.5 106.68))",
    ];
    edit(&around, &[(WIRE, &pieces.join("\n"), 1)]);
    let mut h = compared(around, schematic(REPEATED));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
}

#[test]
fn a_change_in_one_file_counts_at_each_of_its_places_only() {
    let path = copy(REPEATED, "sheets-changes-places", "");
    let clamp = path.with_file_name("draw-57_repeated_circuit_clamp.kicad_sch");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 43.18 52.07 0)"#);
    edit(&clamp, &[(&value("1k"), &value("2k"), 1)]);

    let mut h = compared(path, schematic(REPEATED));
    // With the page of the sheet
    assert_says(&h, &["1 change · 6", "1 change · 7"]);
    for (sheet, change) in [("Clamp A", "Changed: R501"), ("Clamp B", "Changed: R601")] {
        rest_on_row(&mut h, sheet);
        assert_eq!(named(&h), [change], "{sheet}");
    }
    rest_on_row(&mut h, "Ladder A");
    assert_says(&h, &["Ladder A"]);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_sheet_that_is_gone_names_its_parts_and_a_new_one_is_new_as_a_whole() {
    let without = copy(REPEATED, "sheets-changes-sheet", "");
    cut(&without, "(sheet (at 203.2 99.06)", "(sheet_instances");

    let mut h = compared(without.clone(), schematic(REPEATED));
    assert_says(&h, &["1 change"]);
    let middle = at(&h, 215.9, 106.68);
    rest(&mut h, middle);
    let parts = "With C601, C602, D601, D602, R601, R602";
    assert_says(&h, &["Gone: sheet Clamp B", parts]);

    let mut h = compared(schematic(REPEATED), without);
    let symbol = at(&h, 215.9, 106.68);
    rest(&mut h, symbol);
    assert_eq!(named(&h), ["New: sheet Clamp B"]);
    rest_on_row(&mut h, "Clamp B");
    assert_says(&h, &["New: R601", "New: C602"]);
    let all = named(&h);
    assert!(all.iter().all(|t| t.starts_with("New: ")), "{all:?}");
    rest_on_row(&mut h, "Clamp A");
    assert_eq!(named(&h), [""; 0]);
    open(&mut h, "Clamp B");
    assert!(drawn(&mut h, "changes") > 0);
}

#[test]
fn a_revision_that_cannot_be_read_says_so_over_the_sheet() {
    let missing = copy(BUS, "sheets-changes-missing", "").with_file_name("none.kicad_sch");
    let mut h = compared(schematic(BUS), missing);
    let is_told = |h: &App| {
        let mut texts = texts(h).into_iter();
        texts.any(|t| t.starts_with("What changed since ") && t.contains(" is not known. "))
    };
    assert!(is_told(&h), "{:?}", texts(&h));
    assert!(is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);

    compare_with(&mut h, schematic(BUS));
    assert!(!is_told(&h), "{:?}", texts(&h));
}

fn compare_beside_the_sheet() -> Layout {
    Layout::Horizontal(vec![
        (0.5, Layout::Widget(Box::<CompareView>::default())),
        (0.5, Layout::Widget(Box::<SheetsView>::default())),
    ])
}

#[test]
fn a_row_of_the_compare_page_opens_the_sheet_of_its_part() {
    let path = copy(REPEATED, "sheets-changes-row", "");
    let ladder = path.with_file_name("draw-57_repeated_circuit_ladder_a.kicad_sch");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 43.18 52.07 0)"#);
    edit(&ladder, &[(&value("1k"), &value("2k"), 1)]);
    let mut h = app(options(vec![path], compare_beside_the_sheet));
    compare_with(&mut h, schematic(REPEATED));
    assert!(h.query_by_label("Sheet Ladder A").is_none());

    let rows = h.get_all_by_label("R301");
    let row = rows.min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    row.unwrap().click();
    settle(&mut h);
    let sheet = canvas(&h, "Ladder A");
    let part = place(&h, "Ladder A", (ItemKind::Field, "R301"));
    assert!(sheet.contains(part), "{part:?} in {sheet:?}");
    rest(&mut h, part);
    assert_says(&h, &["Changed: R301", "Value: 1k to 2k"]);
    rest(&mut h, sheet.left_bottom() + vec2(3.0, -3.0));
    assert_eq!(named(&h), [""; 0]);
}

/// Moves everything on a sheet file 12.7 mm to the right; what the library symbols draw stays
fn move_all(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let library = text.find("(lib_symbols").unwrap();
    let mut depth = 0;
    let mut is_quoted = false;
    let end = text[library..].find(|c: char| {
        match c {
            '"' => is_quoted = !is_quoted,
            '(' if !is_quoted => depth += 1,
            ')' if !is_quoted => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    let (library, items) = text.split_at(library + end.unwrap());
    let mut moved = library.to_owned();
    let mut rest = items;
    while let Some(at) = ["(at ", "(xy "].iter().filter_map(|s| rest.find(s)).min() {
        let (before, place) = rest.split_at(at + 4);
        let (x, after) = place.split_once(' ').unwrap();
        let x: f64 = x.parse().unwrap();
        moved.push_str(&format!("{before}{:.4} ", x + 12.7));
        rest = after;
    }
    moved.push_str(rest);
    std::fs::write(path, moved).unwrap();
}

/// Puts more items on a sheet file
fn add(path: &Path, items: &str) {
    let end = "(sheet_instances";
    edit(path, &[(end, &format!("{items}\n{end}"), 1)]);
}

/// A sheet with no-connect flags, and none on the pins of its connectors
const FLAGS: &str = "wire-9_flagged_required_pins";
/// A root with buses to three sheets, which take wires from them by entries
const BUSES: &str = "wire-1_bus_member_named_on_root/wire-1_bus_member_named_on_root";

#[test]
fn a_whole_sheet_moved_has_no_changes() {
    let flags = copy(FLAGS, "sheets-changes-all-flags", "");
    move_all(&flags);
    let sheets = copy(REPEATED, "sheets-changes-all-sheets", "");
    move_all(&sheets);
    let buses = copy(BUSES, "sheets-changes-all-buses", "");
    move_all(&buses);
    move_all(&buses.with_file_name("wire-1_bus_member_named_on_root_relays.kicad_sch"));
    for (now, was) in [(flags, FLAGS), (sheets, REPEATED), (buses, BUSES)] {
        let h = compared(now, schematic(was));
        assert!(!is_off(&h), "{was}");
        assert!(!has_count(&h), "{was}: {:?}", texts(&h));
    }
}

#[test]
fn a_no_connect_flag_is_marked_with_its_pin() {
    let without = copy(FLAGS, "sheets-changes-flag", "");
    cut(&without, "(no_connect (at 88.9 53.34)", "\n");

    let mut h = compared(without.clone(), schematic(FLAGS));
    assert_says(&h, &["1 change"]);
    let flag = at(&h, 88.9, 53.34);
    rest(&mut h, flag);
    let gone = named(&h);
    assert_eq!(gone.len(), 1, "{gone:?}");
    let pin = gone[0].strip_prefix("Gone: no-connect flag on U1.");
    let pin = pin.unwrap_or_else(|| panic!("{gone:?}")).to_owned();

    let mut h = compared(schematic(FLAGS), without);
    let flag = at(&h, 88.9, 53.34);
    rest(&mut h, flag);
    assert_eq!(named(&h), [format!("New: no-connect flag on U1.{pin}")]);
    // Another one that is as it was
    let flag = at(&h, 88.9, 58.42);
    rest(&mut h, flag);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_bus_and_an_entry_that_are_gone_are_marked() {
    let path = copy(BUSES, "sheets-changes-bus", "");
    cut(&path, "(bus (pts (xy 30.48 50.8) (xy 330.2 50.8))", "\n");
    let mut h = compared(path, schematic(BUSES));
    let bus = at(&h, 180.0, 50.8);
    rest(&mut h, bus);
    assert_eq!(named(&h), ["Gone: bus {RELAY_LINES}"]);
    // The other branch of the same bus
    let bus = at(&h, 180.0, 35.56);
    rest(&mut h, bus);
    assert_eq!(named(&h), [""; 0]);

    let path = copy(BUSES, "sheets-changes-entry", "");
    let relays = path.with_file_name("wire-1_bus_member_named_on_root_relays.kicad_sch");
    cut(&relays, "(bus_entry (at 30.48 40.64)", "\n");
    let mut h = page(path);
    open(&mut h, "Relays");
    compare_with(&mut h, schematic(BUSES));
    let entry = at(&h, 31.75, 41.91);
    rest(&mut h, entry);
    let gone = named(&h);
    let is_entry = |t: &String| t.starts_with("Gone: bus entry of ");
    assert!(gone.iter().any(is_entry), "{gone:?}");
    let other = at(&h, 31.75, 36.83);
    rest(&mut h, other);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_junction_is_marked_only_where_it_joins_two_nets() {
    // Two nets that cross
    let crossed = |scratch: &str, junction: &str| {
        let path = copy(BUS, scratch, "");
        // In a file of KiCad 8 a junction joins only what ends at it
        edit(&path, &[("(version 20231120)", "(version 20250114)", 1)]);
        let items = [
            "(wire (pts (xy 101.6 125.73) (xy 101.6 139.7)) (stroke (width 0) (type default)))",
            "(wire (pts (xy 91.44 134.62) (xy 111.76 134.62)) (stroke (width 0) (type default)))",
            r#"(label "SENS_EN" (at 91.44 134.62 0) (effects (font (size 1.27 1.27))))"#,
            junction,
        ];
        add(&path, &items.join("\n"));
        path
    };
    let was = crossed("sheets-changes-crossed", "");
    let joined = "(junction (at 101.6 134.62) (diameter 0) (color 0 0 0 0))";
    let joined = crossed("sheets-changes-joined", joined);
    for (now, old, kind) in [(&joined, &was, "New"), (&was, &joined, "Gone")] {
        let mut h = compared(now.clone(), old.clone());
        let junction = at(&h, 101.6, 134.62);
        rest(&mut h, junction);
        let named = named(&h);
        let start = format!("{kind}: junction on ");
        assert!(named.iter().any(|t| t.starts_with(&start)), "{named:?}");
    }

    let idle = "(junction (at 101.6 129.54) (diameter 0) (color 0 0 0 0))";
    let idle = crossed("sheets-changes-idle", idle);
    let mut h = compared(idle, was);
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
}

#[test]
fn a_pin_of_a_sheet_symbol_is_marked_when_it_is_gone_or_of_another_type() {
    let pin = r#"(pin "IN" input (at 203.2 106.68 180)"#;
    let path = copy(REPEATED, "sheets-changes-pin-type", "");
    edit(&path, &[(pin, &pin.replace("input", "passive"), 1)]);
    let mut h = compared(path, schematic(REPEATED));
    assert_says(&h, &["1 change"]);
    let place = at(&h, 204.8, 106.68);
    rest(&mut h, place);
    let what = ["Changed: pin IN of sheet Clamp B", "Type: input to passive"];
    assert_says(&h, &what);
    // The same pin of the sheet beside it
    let place = at(&h, 128.6, 106.68);
    rest(&mut h, place);
    assert_eq!(named(&h), [""; 0]);

    let path = copy(REPEATED, "sheets-changes-pin-gone", "");
    cut(&path, pin, "\n");
    let mut h = compared(path, schematic(REPEATED));
    let place = at(&h, 204.8, 106.68);
    rest(&mut h, place);
    assert_eq!(named(&h), ["Gone: pin IN of sheet Clamp B"]);
}

#[test]
fn a_net_of_another_net_class_is_marked_at_its_labels() {
    let with_class = |scratch: &str, net: &str| {
        let path = copy(BUS, scratch, "");
        let project = format!(
            r#"{{"net_settings": {{
                "classes": [{{"name": "Default", "priority": 2147483647}}, {{"name": "Fast", "priority": 0}}],
                "netclass_patterns": [{{"netclass": "Fast", "pattern": "{net}"}}]
            }}}}"#
        );
        std::fs::write(path.with_extension("kicad_pro"), project).unwrap();
        path
    };
    let was = with_class("sheets-changes-class-was", "/A_SCL");
    let now = with_class("sheets-changes-class-now", "/A_S*");
    let mut h = compared(now, was.clone());
    assert_says(&h, &["1 change"]);
    // KiCad fills the rules that a class leaves out from the default one, and names both
    let label = place(&h, BUS, (ItemKind::Label, "/A_SDA"));
    rest(&mut h, label);
    assert_says(
        &h,
        &["Changed: net /A_SDA", "Net class: Default to Fast,Default"],
    );
    let label = place(&h, BUS, (ItemKind::Label, "/A_SCL"));
    rest(&mut h, label);
    assert_eq!(named(&h), [""; 0]);

    let unknown = "Net classes are not compared: only one of the two revisions has a KiCad project file, which assigns them";
    let switch = h.get_by_label(SWITCH).rect().center();
    rest(&mut h, switch);
    assert!(!texts(&h).iter().any(|t| t == unknown), "{:?}", texts(&h));

    // A side without its project file: its classes are not known, so no net is marked and the switch says why
    let mut h = compared(was, schematic(BUS));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
    assert!(!has_count(&h), "{:?}", texts(&h));
    let switch = h.get_by_label(SWITCH).rect().center();
    rest(&mut h, switch);
    assert_says(&h, &[unknown]);
}

#[test]
fn the_switch_says_what_has_no_marks() {
    let mut h = compared(schematic(BUS), schematic(BUS));
    let switch = h.get_by_label(SWITCH).rect().center();
    rest(&mut h, switch);
    let is_told = |t: &String| t.starts_with("Not marked, and not counted in the tree: ");
    assert!(texts(&h).iter().any(is_told), "{:?}", texts(&h));
}
