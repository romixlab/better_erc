//! The drawn things that stand for no part, pin or net: each is selected with a click and has details.

use super::{App, click, drawing, page, place, rest, selected, sheets_view, texts};
use crate::support::{app, options, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::model::Pt;
use better_erc::workspace::query::SheetItem;
use better_erc::workspace::{DrawnAt, Item, ItemRef};
use better_erc_app::session::Request;
use egui::Pos2;
use egui_kittest::kittest::Queryable;
use paint_list::kurbo::Point;
use std::path::{Path, PathBuf};

/// A sheet with texts, a table, shapes, a bus and one net, and without parts
const SHEET: &str = "drawn_things";

fn file() -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../better_erc/tests/fixtures");
    fixtures.join(SHEET).with_extension("kicad_sch")
}

/// The app with its inspector on the sheet
fn sheet() -> App {
    let mut options = options(vec![file()], sheets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.get_by_label("Sheets").click();
    settle(&mut h);
    h
}

/// A place on an item where nothing smaller lies
pub(super) fn on(item: &SheetItem) -> Pt {
    let r = item.rect;
    let line = item.line.or_else(|| item.outline.first().copied());
    match line {
        // Beside the middle, where other wires and lines begin
        Some(l) => Pt::new((3 * l.a.x + l.b.x) / 4, (3 * l.a.y + l.b.y) / 4),
        None => Pt::new((r.min.x + r.max.x) / 2, (r.min.y + r.max.y) / 2),
    }
}

pub(super) fn on_screen(h: &App, at: Pt) -> Pos2 {
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    sight.to_screen(Point::new(at.x as f64, at.y as f64))
}

#[test]
fn a_click_selects_every_drawn_thing_and_the_inspector_says_what_it_is() {
    let mut h = sheet();
    let items = drawing(&h, SHEET).items().to_vec();
    let mut count = 0;
    for item in items.iter() {
        let Some(own) = &item.drawn else { continue };
        count += 1;
        // Long enough after the last click, else it is a double click
        h.run_steps(20);
        let at = on_screen(&h, on(item));
        click(&mut h, at);
        settle(&mut h);
        let want: Vec<String> = item.selects().iter().map(ToString::to_string).collect();
        assert_eq!(selected(&h), want, "{:?}", own.at);
        let texts = texts(&h);
        let says = |what: &str| texts.iter().any(|t| t == what);
        assert!(says(own.at.kind().title()), "{:?}: {texts:?}", own.at);
        assert!(!says("The design has this item no more."), "{:?}", own.at);
    }
    // 2 wires, 1 bus and its entry, a junction, a flag, a label, a text, a box, 2 cells, 4 shapes, the title block
    assert_eq!(count, 16);
}

#[test]
fn a_click_on_a_wire_selects_the_net_and_keeps_which_segment() {
    let mut h = sheet();
    let items = drawing(&h, SHEET).items().to_vec();
    let wire = |at| {
        items
            .iter()
            .find(|i| i.drawn.as_ref().is_some_and(|d| d.at == at))
    };
    let [first, second] = [0, 1].map(|i| wire(DrawnAt::Wire(i)).expect("it is drawn"));
    assert_eq!(first.items, second.items, "they are one net");
    for one in [first, second] {
        h.run_steps(20);
        let at = on_screen(&h, on(one));
        click(&mut h, at);
        settle(&mut h);
        let selection = h.state().session().focus().selection;
        let is_net = |i: &&ItemRef| matches!(i.item, Item::Net(_));
        assert_eq!(selection.iter().filter(is_net).count(), 1);
        let own = &one.drawn.as_ref().unwrap().item;
        assert!(selection.contains(own), "{selection:?}");
        assert_eq!(selection.len(), 2);
        let texts = texts(&h);
        for text in ["net", "Clicked on the sheet (1)", "wire"] {
            assert!(
                texts.iter().any(|t| t.starts_with(text)),
                "{text}: {texts:?}"
            );
        }
    }
}

#[test]
fn a_text_says_what_it_reads_and_one_that_is_gone_says_so() {
    let mut h = sheet();
    let items = drawing(&h, SHEET).items().to_vec();
    let text = items.iter().find(|i| i.kind == ItemKind::Text).unwrap();
    let own = text.drawn.as_ref().unwrap().item.clone();
    let select = |h: &mut App, item: ItemRef| {
        h.state().session().apply([Request::Select(vec![item])]);
        settle(h);
        texts(h)
    };
    let says = select(&mut h, own.clone());
    assert!(
        says.iter().any(|t| t == "Set the address first"),
        "{says:?}"
    );

    let gone = own.to_string().replace("000000000008", "0000000000ff");
    let says = select(&mut h, gone.parse().unwrap());
    let line = "The design has this item no more.";
    assert!(says.iter().any(|t| t == line), "{says:?}");
}

#[test]
fn the_field_of_a_part_selects_the_part_and_says_which_field() {
    let mut h = page(crate::support::schematic(super::PARTS));
    let at = place(&h, super::PARTS, (ItemKind::Field, "R501"));
    rest(&mut h, at);
    click(&mut h, at);
    settle(&mut h);
    let names = selected(&h);
    assert!(names[0].ends_with("/R501"), "{names:?}");
    assert!(names[1].contains("/drawn:/:field:"), "{names:?}");
}
