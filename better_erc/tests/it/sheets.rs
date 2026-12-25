//! The sheets of a design: the tree, and one sheet with the names it has in its place.

use better_erc::edit::{Hit, ItemId};
use better_erc::workspace::query::{SheetDrawing, SheetItem, SheetRow, SheetTree};
use better_erc::workspace::{
    DrawnAt, DrawnKind, Item, ItemRef, OpenSpec, Scope, Selection, Workspace, WorkspaceOptions,
};
use erc_analysis::scene::ItemKind;
use erc_model::Pt;
use erc_model::drawing_sheet::LaidItem;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(120);

const REPEATED: &str =
    "test_schematics/sources/draw-57_repeated_circuit/draw-57_repeated_circuit.kicad_sch";
const NETLIST: &str = "erc_kicad/tests/fixtures/hierarchy.kicad10.net";

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

/// Everything of one design of this repo
fn design(name: &str) -> Selection {
    let (workspace, _events) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    workspace.open(OpenSpec::new(file(name)));
    assert!(workspace.wait_idle(HANG), "a load hangs");
    workspace.select(&Scope::default())
}

fn rows(on: &Selection) -> Vec<SheetRow> {
    let trees: Vec<SheetTree> = on.sheets();
    assert_eq!(trees.len(), 1, "{trees:?}");
    trees.into_iter().flat_map(|t| t.sheets).collect()
}

fn drawing(on: &Selection, name: &str) -> SheetDrawing {
    let rows = rows(on);
    let row = rows.iter().find(|r| r.sheet.name == name).unwrap();
    on.sheet(&row.sheet.item).unwrap()
}

/// The references of the parts of a sheet as they show
fn references(on: &SheetDrawing) -> Vec<String> {
    let symbols = on.geometry().symbols.iter().enumerate();
    let texts = symbols.filter(|(_, s)| !s.power).flat_map(|(i, s)| {
        let fields = s.fields.iter().filter(|f| f.name == "Reference");
        fields.map(move |f| on.field_text(i, f))
    });
    texts.collect()
}

#[test]
fn the_tree_has_every_sheet_under_its_parent() {
    let rows = rows(&design(REPEATED));
    let names: Vec<(usize, &str)> = rows
        .iter()
        .map(|r| (r.depth, r.sheet.name.as_str()))
        .collect();
    assert_eq!(names[0], (0, "draw-57_repeated_circuit"));
    assert_eq!(names.len(), 7, "{names:?}");
    assert!(names[1..].iter().all(|(depth, _)| *depth == 1), "{names:?}");
    let root = Some(&rows[0].sheet.item);
    assert!(rows[1..].iter().all(|r| r.parent.as_ref() == root));
    assert!(rows.iter().all(|r| r.is_drawn));
}

#[test]
fn a_file_placed_twice_has_the_references_of_each_place() {
    let on = design(REPEATED);
    let (a, b) = (drawing(&on, "Clamp A"), drawing(&on, "Clamp B"));
    assert_eq!(a.geometry(), b.geometry());
    assert_eq!(
        references(&a),
        ["R501", "D501", "D502", "C501", "R502", "C502"]
    );
    assert_eq!(
        references(&b),
        ["R601", "D601", "D602", "C601", "R602", "C602"]
    );
}

#[test]
fn a_netlist_has_sheets_without_a_drawing() {
    let on = design(NETLIST);
    let rows = rows(&on);
    assert!(rows.len() > 1, "{rows:?}");
    assert!(rows.iter().all(|r| !r.is_drawn));
    assert!(on.sheet(&rows[0].sheet.item).is_none());
}

const SHEET_PINS: &str = "test_schematics/sources/wire-4_sheet_pins/wire-4_sheet_pins.kicad_sch";

/// The item a click in the middle of `item` finds
fn clicked<'a>(on: &'a SheetDrawing, item: &SheetItem) -> &'a SheetItem {
    let at = item.rect.center();
    let hit = on
        .hit(0..on.items().len(), at, 0)
        .expect("something is there");
    &on.items()[hit]
}

fn of_kind(on: &SheetDrawing, kind: ItemKind) -> impl Iterator<Item = &SheetItem> {
    on.items().iter().filter(move |i| i.kind == kind)
}

#[test]
fn a_click_finds_the_smallest_item_there() {
    let on = design(REPEATED);
    let sheet = drawing(&on, "Clamp B");
    let mut pins = of_kind(&sheet, ItemKind::Pin);
    let pin = pins.find(|i| i.name == "R601.1").unwrap();
    assert_eq!(clicked(&sheet, pin).kind, ItemKind::Pin);
    assert_eq!(pin.items.len(), 1);
    let mut fields = of_kind(&sheet, ItemKind::Field);
    let field = fields.find(|i| i.name == "R601").unwrap();
    assert_eq!(clicked(&sheet, field).items, field.items);
    let of_part = |i: &&SheetItem| i.kind == ItemKind::Field && i.name == "R601";
    let hits = sheet.items().iter().filter(of_part).map(Hit::from);
    let names: Vec<Option<String>> = hits
        .inspect(|h| assert_eq!(h.id, Some(ItemId(pin.uuid.clone()))))
        .map(|h| h.field)
        .collect();
    assert!(names.contains(&Some("Reference".into())), "{names:?}");
    assert!(names.contains(&Some("Value".into())), "{names:?}");
    assert_eq!(Hit::from(pin).field, None);
    let far = Pt::new(-50_000_000, -50_000_000);
    assert_eq!(sheet.hit(0..sheet.items().len(), far, 0), None);
    let sizes = sheet
        .items()
        .iter()
        .map(|i| i.rect.width() * i.rect.height());
    assert!(sizes.is_sorted());
}

#[test]
fn a_line_is_hit_within_reach_only() {
    let on = design(REPEATED);
    let sheet = drawing(&on, "Clamp A");
    let wire = of_kind(&sheet, ItemKind::Wire).next().unwrap();
    let middle = wire.rect.center();
    let beside = match wire.rect.height() {
        0 => Pt::new(middle.x, middle.y + 1_000),
        _ => Pt::new(middle.x + 1_000, middle.y),
    };
    assert!(wire.touches(middle, 0));
    assert!(!wire.touches(beside, 999));
    assert!(wire.touches(beside, 1_000));
}

#[test]
fn each_place_of_a_file_has_its_own_parts_and_nets() {
    let on = design(REPEATED);
    let (a, b) = (drawing(&on, "Clamp A"), drawing(&on, "Clamp B"));
    let own_of = |on: &SheetDrawing, kind| -> Vec<ItemRef> {
        of_kind(on, kind).flat_map(|i| i.items.to_vec()).collect()
    };
    let (in_a, in_b) = (own_of(&a, ItemKind::Pin), own_of(&b, ItemKind::Pin));
    assert_eq!(in_a.len(), in_b.len());
    assert!(!in_a.is_empty() && in_a.iter().all(|i| !in_b.contains(i)));
    let (in_a, in_b) = (own_of(&a, ItemKind::Wire), own_of(&b, ItemKind::Wire));
    assert!(!in_a.is_empty() && in_a.iter().any(|i| !in_b.contains(i)));
}

#[test]
fn a_sheet_symbol_stands_for_the_sheet_in_it() {
    let on = design(SHEET_PINS);
    let rows = rows(&on);
    let root = on.sheet(&rows[0].sheet.item).unwrap();
    let boxes: Vec<&SheetItem> = of_kind(&root, ItemKind::Sheet).collect();
    assert!(!boxes.is_empty());
    for item in boxes {
        let row = rows.iter().find(|r| r.sheet.item == item.items[0]).unwrap();
        assert_eq!(row.sheet.name, item.name);
        assert_eq!(row.parent.as_ref(), Some(&rows[0].sheet.item));
    }
}

#[test]
fn a_net_through_a_sheet_pin_is_shown_by_both_sheets() {
    let on = design(SHEET_PINS);
    let rows = rows(&on);
    let root = on.sheet(&rows[0].sheet.item).unwrap();
    let through = of_kind(&root, ItemKind::SheetPin)
        .find(|i| on.sheets_showing(&i.items).len() > 1)
        .expect("a net goes into a sheet");
    let shown = on.sheets_showing(&through.items);
    assert!(shown.contains(&rows[0].sheet.item), "{shown:?}");
    assert!(shown.iter().any(|s| *s != rows[0].sheet.item));
}

#[test]
fn a_net_with_hidden_pins_alone_is_shown_by_no_sheet() {
    let on = design("test_schematics/sources/wire-10_hidden_power_pins.kicad_sch");
    let board = "wire-10_hidden_power_pins";
    let shown = |item: &str| {
        let item: ItemRef = format!("{board}:{board}/{item}").parse().unwrap();
        on.sheets_showing(&[item]).len()
    };
    assert_eq!(shown("net:VDD"), 0);
    assert_eq!(shown("net:VCC"), 1);
    // The pin itself has its part's sheet: a finding on it is marked there
    assert_eq!(shown("U2.5"), 1);
}

/// Designs that together have drawn things of all kinds
const KINDS: [&str; 4] = [
    REPEATED,
    "test_schematics/sources/wire-16_bus_members/wire-16_bus_members.kicad_sch",
    "better_erc/tests/fixtures/drawn_things.kicad_sch",
    "erc_kicad/tests/fixtures/geometry.kicad_sch",
];

#[test]
fn every_drawn_thing_can_be_selected_and_found_again_by_its_text_form() {
    let mut kinds = BTreeSet::new();
    for name in KINDS {
        let on = design(name);
        for row in rows(&on) {
            let sheet = on.sheet(&row.sheet.item).expect("it has a drawing");
            let g = sheet.geometry();
            let of = |i: &SheetItem| i.drawn.as_ref().map(|d| d.at);
            let shown: BTreeSet<DrawnAt> = sheet.items().iter().filter_map(of).collect();
            for at in DrawnAt::all(g) {
                let is_shown = match at {
                    DrawnAt::Field { symbol, field } => {
                        let field = &g.symbols[symbol].fields[field];
                        !field.hidden && !field.text.text.is_empty()
                    }
                    DrawnAt::SheetField { sheet, field } => {
                        let field = &g.sheets[sheet].fields[field];
                        !field.hidden && !field.text.text.is_empty()
                    }
                    _ => true,
                };
                assert_eq!(shown.contains(&at), is_shown, "{name}: {at:?}");
            }
            for item in sheet.items() {
                let Some(own) = &item.drawn else { continue };
                kinds.insert(own.at.kind());
                let text = own.item.to_string();
                assert_eq!(text.parse::<ItemRef>().as_ref(), Ok(&own.item));
                assert_eq!(
                    on.sheets_showing(std::slice::from_ref(&own.item)),
                    std::slice::from_ref(&row.sheet.item)
                );
                let detail = on.drawn(&own.item).expect("it is there");
                assert_eq!((detail.at, detail.kind), (own.at, own.at.kind()), "{text}");
                assert_eq!(
                    detail.net.map_or(0, |n| n.1.len()),
                    item.net.len(),
                    "{text}"
                );
                assert_eq!(item.selects().last(), Some(&own.item));
            }
        }
    }
    let missing: Vec<_> = DrawnKind::ALL
        .iter()
        .filter(|k| !kinds.contains(k))
        .collect();
    assert!(missing.is_empty(), "no design has {missing:?}");
}

#[test]
fn a_drawn_thing_says_its_text_and_what_it_belongs_to() {
    let on = design(REPEATED);
    // The second place of the file: its own reference, not the first's
    let sheet = drawing(&on, "Clamp B");
    let field = |i: &&SheetItem| i.name == "R601" && i.field.as_deref() == Some("Reference");
    let field = sheet.items().iter().find(field).unwrap();
    let detail = on.drawn(&field.drawn.as_ref().unwrap().item).unwrap();
    assert_eq!(detail.text, "R601");
    assert_eq!(detail.field.as_deref(), Some("Reference"));
    assert_eq!(detail.of.unwrap().name, "R601");
    assert_eq!(detail.sheet, sheet.sheet);

    // One that is gone is found no more, and its sheet still is
    let gone: ItemRef = field
        .drawn
        .as_ref()
        .unwrap()
        .item
        .to_string()
        .replace(".Reference", ".Gone")
        .parse()
        .unwrap();
    assert!(matches!(gone.item, Item::Drawn { .. }));
    assert_eq!(on.drawn(&gone), None);
    assert_eq!(
        on.sheets_showing(std::slice::from_ref(&gone)),
        std::slice::from_ref(&sheet.sheet.item)
    );
}

/// The numbers that KiCad prints for this design: its root says no page of its own
#[test]
fn the_title_block_has_the_page_number() {
    let on = design(REPEATED);
    for (name, id) in [
        ("draw-57_repeated_circuit", "Id: 1/7"),
        ("Clamp A", "Id: 6/7"),
    ] {
        let laid = drawing(&on, name).drawing_sheet("2026-12-25");
        let texts = laid.items.iter().filter_map(|i| match i {
            LaidItem::Text { text, .. } => Some(text.text.as_str()),
            _ => None,
        });
        let texts: Vec<&str> = texts.collect();
        assert!(texts.contains(&id), "{texts:?}");
    }
}
