//! The select tool: from a click on the sheet to the selection, and to its layer over the sheet.

use super::{
    App, PARTS, REPEATED, canvas, click, drawing, drawn, open, page, place, rest, selected,
    sheets_view, texts,
};
use crate::support::{app_sized, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use egui::{Event, Key, Modifiers, Pos2, Vec2, vec2};
use egui_kittest::kittest::Queryable;
use paint_list::kurbo::Point;
use std::collections::BTreeMap;
use ve_theme::panel::Shown;

const SHEET: &str = PARTS;

#[test]
fn a_click_on_a_part_selects_it_and_draws_its_outline() {
    let mut h = page(schematic(PARTS));
    assert_eq!(drawn(&mut h, "selection"), 0, "nothing is selected");
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    click(&mut h, at);
    settle(&mut h);
    let selection = selected(&h);
    assert!(
        selection.len() == 1 && selection[0].ends_with("/R501"),
        "{selection:?}"
    );
    assert!(drawn(&mut h, "selection") > 0);
    h.snapshot("sheets_selected");

    let corner = canvas(&h, SHEET).left_bottom() + egui::vec2(3.0, -3.0);
    click(&mut h, corner);
    settle(&mut h);
    assert_eq!(selected(&h), Vec::<String>::new());
}

#[test]
fn a_double_click_on_a_sheet_symbol_opens_it() {
    let mut h = page(schematic(REPEATED));
    // A step of the harness is longer than the time between two clicks
    h.ctx
        .options_mut(|o| o.input_options.max_double_click_delay = 2.0);
    // Long enough after the click that opened the page, else this is the third
    h.run_steps(20);
    let root = "draw-57_repeated_circuit";
    let at = place(&h, root, (ItemKind::Sheet, "Clamp B"));
    click(&mut h, at);
    h.step();
    click(&mut h, at);
    settle(&mut h);
    h.get_by_label("Sheet Clamp B");
}

/// A test schematic on a screen with two pixels to the point, in a window so small that the sheet is seen from far:
/// both ends of a resistor are within the reach of a click at its middle
fn far(design: &str) -> App {
    let mut options = options(vec![schematic(design)], sheets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app_sized(options, vec2(1000.0, 560.0), 2.0);
    h.get_by_label("Sheets").click();
    settle(&mut h);
    h
}

/// Clicks when the click before is too long ago for a double click
fn slow_click(h: &mut App, at: Pos2) {
    h.run_steps(25);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.drop_at(at);
    settle(h);
}

/// The names of what is selected, without the board
fn names(h: &App) -> Vec<String> {
    let name = |s: String| s.rsplit('/').next().unwrap_or_default().to_owned();
    selected(h).into_iter().map(name).collect()
}

#[test]
fn a_click_seen_from_far_selects_what_the_pointer_is_on() {
    let mut h = far(PARTS);
    let kinds = [
        ItemKind::Body,
        ItemKind::Pin,
        ItemKind::PinName,
        ItemKind::PinNumber,
        ItemKind::Field,
    ];
    let drawing = drawing(&h, SHEET);
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    assert!(sight.world_per_point() > 640_000.0, "not seen from far");
    let mut missed: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let items = drawing.items().iter();
    for item in items.filter(|i| kinds.contains(&i.kind) && i.is_selectable()) {
        let (a, b) = (item.rect.min, item.rect.max);
        let middle = Point::new((a.x + b.x) as f64 / 2.0, (a.y + b.y) as f64 / 2.0);
        let want: Vec<String> = item.selects().iter().map(ToString::to_string).collect();
        // The mark of a finding can lie there: then it is the second click
        let mut clicks = 0;
        while clicks == 0 || (clicks < 2 && selected(&h) != want) {
            slow_click(&mut h, sight.to_screen(middle));
            clicks += 1;
        }
        if selected(&h) != want {
            let kind = format!("{:?}", item.kind);
            missed.entry(kind).or_default().push(item.name.clone());
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_narrow_page_has_no_part_of_the_sheet_under_the_inspector() {
    let h = far(PARTS);
    let inspector = h.get_by_label("Inspector").rect();
    let sheet = canvas(&h, SHEET);
    assert!(sheet.right() < inspector.left(), "{sheet:?}, {inspector:?}");
}

#[test]
fn a_click_counts_where_the_button_went_down() {
    let mut h = far(PARTS);
    // The next pin is this far down
    let (first, next) = ("U501.17", "U501.18");
    let at = place(&h, SHEET, (ItemKind::Pin, first));
    let by = place(&h, SHEET, (ItemKind::Pin, next)) - at;
    assert!(by.length() < 6.0, "{by:?} is a drag");
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.hover_at(at + by);
    h.step();
    h.drop_at(at + by);
    settle(&mut h);
    assert_eq!(names(&h), [first]);
}

#[test]
fn the_room_between_the_pins_selects_a_part_without_a_body() {
    let mut h = far(REPEATED);
    open(&mut h, "Clamp A");
    let drawing = drawing(&h, "Clamp A");
    let has_body = drawing.items().iter().any(|i| i.kind == ItemKind::Body);
    assert!(!has_body, "the parts of this sheet are without graphics");
    let pins = ["R501.1", "R501.2"].map(|p| place(&h, "Clamp A", (ItemKind::Pin, p)));
    slow_click(&mut h, pins[0].lerp(pins[1], 0.5));
    assert_eq!(names(&h), ["R501"]);
}

#[test]
fn a_second_click_selects_what_lies_under_and_the_tooltip_says_so() {
    let mut h = far(PARTS);
    // The name of a pin lies in the body of its part
    let at = place(&h, SHEET, (ItemKind::PinName, "U501.17"));
    rest(&mut h, at);
    // The tooltip waits for a moment
    h.run_steps(60);
    let says = |h: &App, text: &str| {
        let texts = texts(h);
        assert!(texts.iter().any(|t| t == text), "no {text:?} in {texts:?}");
    };
    says(&h, "A second click here selects the part U501");
    slow_click(&mut h, at);
    assert_eq!(names(&h), ["U501.17"]);
    // The harness takes the pointer away with the button, and the tooltip waits for a moment
    rest(&mut h, at);
    h.run_steps(60);
    says(&h, "The next click here selects the part U501");
    slow_click(&mut h, at);
    assert_eq!(names(&h), ["U501"]);
    slow_click(&mut h, at);
    assert_eq!(names(&h), ["U501.17"]);
}

fn drag_with(h: &mut App, modifiers: Modifiers, (from, to): (Pos2, Pos2)) {
    h.run_steps(25);
    h.event(Event::ModifiersChanged(modifiers));
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for part in [0.5, 1.0] {
        h.hover_at(from.lerp(to, part));
        h.step();
    }
    h.drop_at(to);
    h.step();
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    settle(h);
}

#[test]
fn a_drag_with_shift_selects_in_a_frame_and_one_without_moves_the_sheet() {
    let mut h = far(PARTS);
    let part = super::on_screen(&h, SHEET, (ItemKind::Body, "R501"));
    let (left, right) = (part.left_top(), part.right_bottom());
    let out = Vec2::splat(1.0);

    // To the right: the body is whole in it, the pins and the wires are not
    drag_with(&mut h, Modifiers::SHIFT, (left - out, right + out));
    assert_eq!(names(&h), ["R501"]);
    let after = super::on_screen(&h, SHEET, (ItemKind::Body, "R501"));
    assert_eq!(after, part, "the sheet moved");

    // Only half of it
    let middle = part.center();
    drag_with(&mut h, Modifiers::SHIFT, (left - out, middle));
    assert_eq!(names(&h), Vec::<String>::new());
    // The same frame the other way takes what it touches
    drag_with(&mut h, Modifiers::SHIFT, (middle, left - out));
    assert!(names(&h).contains(&"R501".to_owned()), "{:?}", names(&h));

    // With Ctrl it adds
    slow_click(&mut h, right + vec2(0.0, 150.0));
    let other = super::on_screen(&h, SHEET, (ItemKind::Body, "R503"));
    let around = |r: egui::Rect| (r.left_top() - out, r.right_bottom() + out);
    drag_with(&mut h, Modifiers::SHIFT, around(part));
    let both = Modifiers::SHIFT | Modifiers::COMMAND;
    drag_with(&mut h, both, around(other));
    assert_eq!(names(&h), ["R501", "R503"]);

    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(names(&h), Vec::<String>::new());

    let to = left + vec2(40.0, 30.0);
    drag_with(&mut h, Modifiers::NONE, (left, to));
    let moved = super::on_screen(&h, SHEET, (ItemKind::Body, "R501"));
    assert!((moved.min - part.min - vec2(40.0, 30.0)).length() < 0.1);
    assert_eq!(names(&h), Vec::<String>::new());
}

#[test]
fn escape_clears_the_selection_with_the_pointer_beside_the_sheet() {
    let mut h = far(PARTS);
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    slow_click(&mut h, at);
    assert_eq!(names(&h), ["R501"]);
    h.hover_at(Pos2::new(5.0, 5.0));
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(names(&h), Vec::<String>::new());
}

#[test]
fn a_selection_with_the_inspector_closed_is_named_in_the_bottom_bar() {
    let mut h = far(PARTS);
    let shown = |h: &App| h.state().shell().chrome().right_panel_state().shown;
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    slow_click(&mut h, at);
    let text = "R501 selected: open the inspector";
    assert_eq!(shown(&h), Shown::Open);
    assert!(h.query_by_label(text).is_none(), "the inspector shows it");

    // On its rail, then hidden
    for state in [Shown::Rail, Shown::Hidden] {
        let steps = if state == Shown::Rail { 1 } else { 2 };
        for _ in 0..steps {
            h.get_by_label_contains("Right panel").click();
            settle(&mut h);
        }
        assert_eq!(shown(&h), state);
        let at = place(&h, SHEET, (ItemKind::Body, "R503"));
        let before = item_places(&h);
        slow_click(&mut h, at);
        assert_eq!(item_places(&h), before, "the sheet moved");
        assert_eq!(shown(&h), state, "it opens only when asked");
        h.get_by_label("R503 selected: open the inspector").click();
        settle(&mut h);
        assert_eq!(shown(&h), Shown::Open, "from {state:?}");
        assert_eq!(names(&h), ["R503"]);
    }
}

fn item_places(h: &App) -> [Pos2; 2] {
    ["R501", "U501"].map(|part| place(h, SHEET, (ItemKind::Body, part)))
}

#[test]
fn a_selected_pin_is_lit_with_its_name_and_number() {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let mut h = far(PARTS);
        h.ctx.set_theme(theme);
        settle(&mut h);
        let at = place(&h, SHEET, (ItemKind::Pin, "U501.17"));
        let texts = [ItemKind::PinName, ItemKind::PinNumber];
        let texts = texts.map(|kind| place(&h, SHEET, (kind, "U501.17")));
        let before = h.render().expect("a GPU or its emulation");
        h.hover_at(at);
        settle(&mut h);
        let hovered = h.render().expect("a GPU or its emulation");
        slow_click(&mut h, at);
        h.hover_at(Pos2::new(5.0, 5.0));
        settle(&mut h);
        let lit = h.render().expect("a GPU or its emulation");
        assert_eq!(names(&h), ["U501.17"]);

        // How many pixels around the pin changed: a tooltip is further away than this
        let changed = |to: &image::RgbaImage| {
            let around = texts.iter().map(|at| {
                let (x, y) = ((at.x * 2.0) as u32, (at.y * 2.0) as u32);
                let square = (x - 4..=x + 4).flat_map(|x| (y - 4..=y + 4).map(move |y| (x, y)));
                let square =
                    square.filter(|(x, y)| before.get_pixel(*x, *y) != to.get_pixel(*x, *y));
                square.count()
            });
            around.collect::<Vec<_>>()
        };
        let (hovered, lit) = (changed(&hovered), changed(&lit));
        assert!(lit.iter().all(|n| *n > 60), "{theme:?}: {lit:?} of 81");
        assert!(
            hovered.iter().zip(&lit).all(|(h, l)| h < l),
            "{theme:?}: {hovered:?}, {lit:?}"
        );
    }
}
