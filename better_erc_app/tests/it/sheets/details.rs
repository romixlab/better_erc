//! A click on each kind of thing on a sheet, and what the inspector says of it.

use super::drawn::{on, on_screen};
use super::{App, PARTS, REPEATED, click, drawing, selected, sheets_view};
use crate::support::{app, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::query::SheetItem;
use better_erc::workspace::{DrawnAt, DrawnKind};
use better_erc_app::views::{CalcView, NetsView, SheetsView, TraceView};
use egui::OutputCommand;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::Layout;

const BUS: &str = "draw-59_bus_breakout_labels";

/// The Sheets page and the inspector on a sheet of a test schematic
fn with_inspector(design: &str, name: &str, layout: fn() -> Layout) -> App {
    let mut options = options(vec![schematic(design)], layout);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.get_by_label("Sheets").click();
    settle(&mut h);
    if h.query_by_label(&format!("Sheet {name}")).is_none() {
        super::open(&mut h, name);
    }
    h
}

/// Clicks the first item of the sheet that `is` takes
fn pick(h: &mut App, sheet: &str, is: impl Fn(&SheetItem) -> bool) {
    let items = drawing(h, sheet).items().to_vec();
    let item = items.iter().find(|i| is(i)).expect("the sheet has it");
    let at = on_screen(h, on(item));
    click(h, at);
    settle(h);
    let names = selected(h);
    for own in item.selects().iter() {
        assert!(names.contains(&own.to_string()), "{own}: {names:?}");
    }
}

fn is(kind: ItemKind, name: &'static str) -> impl Fn(&SheetItem) -> bool {
    move |item| item.kind == kind && item.name == name
}

fn is_drawn(kind: DrawnKind) -> impl Fn(&SheetItem) -> bool {
    move |item| item.drawn.as_ref().is_some_and(|d| d.at.kind() == kind)
}

/// Whether the app says each of the texts, also below the edge of the panel
fn says(h: &App, texts: &[&str]) {
    for text in texts {
        let found = h.query_all_by_label_contains(text).count();
        assert!(found > 0, "{text:?} is not said");
    }
}

/// Whether the last frame asked for a page in the browser
fn opens(h: &App) -> bool {
    let commands = &h.output().platform_output.commands;
    let is_open = |c: &OutputCommand| matches!(c, OutputCommand::OpenUrl(_));
    commands.iter().any(is_open)
}

#[test]
fn a_no_connect_shows_the_pin_it_is_on() {
    const DESIGN: &str = "ana-20_analog_input_rating";
    let mut h = with_inspector(DESIGN, DESIGN, sheets_view);
    let items = drawing(&h, DESIGN).items().to_vec();
    let flag = items.iter().find(|i| is_drawn(DrawnKind::NoConnect)(i));
    let at = on_screen(&h, on(flag.expect("the sheet has one")));
    // The pin is over the flag: the second click takes what lies under
    for _ in 0..2 {
        h.run_steps(20);
        click(&mut h, at);
        settle(&mut h);
    }
    assert!(selected(&h)[0].contains(":no-connect:"));
    h.get_by_label("Pin");
    assert_eq!(h.query_all_by_label_contains("It is on no pin").count(), 0);
}

#[test]
fn a_part_shows_its_ratings_role_and_datasheet() {
    let mut h = with_inspector(PARTS, PARTS, sheets_view);
    pick(&mut h, PARTS, is(ItemKind::Body, "R501"));
    let rows = [
        "Role",
        "pull resistor",
        "Datasheet",
        "Ratings (",
        "Pins (2)",
    ];
    says(&h, &rows);
    // Without an order code there is nothing to find a document by
    let open = h.get_by_label("Open document");
    assert!(open.accesskit_node().is_disabled());
}

#[test]
fn a_part_links_to_its_calculations() {
    fn views() -> Layout {
        Layout::tabs_of(vec![
            Box::<SheetsView>::default(),
            Box::<CalcView>::default(),
        ])
    }
    const DESIGN: &str = "pas-23_high_voltage_divider";
    let mut h = with_inspector(DESIGN, DESIGN, views);
    pick(&mut h, DESIGN, is(ItemKind::Field, "R1"));
    says(&h, &["Calculations ("]);
    let entry = h.query_all_by_label_contains("ivider: ").next();
    entry.expect("R1 is in a divider").click_accesskit();
    settle(&mut h);
    let canvas = format!("Sheet {DESIGN}");
    let sheet = h.query_by_label(&canvas);
    assert!(sheet.is_none(), "the Calculations page is in front");
}

#[test]
fn a_web_address_opens_on_a_click_alone() {
    let mut h = with_inspector(PARTS, PARTS, sheets_view);
    let items = drawing(&h, PARTS).items().to_vec();
    let bodies = items.iter().filter(|i| i.kind == ItemKind::Body);
    for name in bodies.map(|b| b.name.clone()) {
        h.run_steps(20);
        pick(&mut h, PARTS, |i| {
            i.kind == ItemKind::Body && i.name == name
        });
        assert!(!opens(&h), "a selection alone opens nothing");
        let link = h.query_all_by_label_contains("https://").next();
        let Some(link) = link else { continue };
        link.click();
        let is_opened = (0..3).any(|_| {
            h.step();
            opens(&h)
        });
        assert!(is_opened);
        return;
    }
    panic!("no part has a web address");
}

#[test]
fn a_pin_shows_its_limits_and_a_net_what_is_on_it() {
    let mut h = with_inspector(PARTS, PARTS, sheets_view);
    pick(&mut h, PARTS, is(ItemKind::Pin, "U502.7"));
    let limits = [
        "Levels go by",
        "Drives",
        "High from",
        "Absolute maximum",
        "Takes 5 V",
        "At reset",
    ];
    says(&h, &limits);

    h.run_steps(20);
    pick(&mut h, PARTS, is(ItemKind::Wire, "/SDA_U7"));
    let around = [
        "SDA of I2C",
        "Drivers (",
        "Pulls (",
        "10 kΩ",
        "Levels (",
        "Leaves by",
    ];
    says(&h, &around);
    says(&h, &["Clicked on the sheet (1)", "Length", " mm"]);
}

#[test]
fn a_net_opens_its_trace_and_its_row() {
    fn views() -> Layout {
        Layout::tabs_of(vec![
            Box::<SheetsView>::default(),
            Box::<NetsView>::default(),
            Box::<TraceView>::default(),
        ])
    }
    let mut h = with_inspector(PARTS, PARTS, views);
    pick(&mut h, PARTS, is(ItemKind::Wire, "/SDA_U7"));
    let before = selected(&h);
    // The tab of the page has the same name
    let trace = h
        .get_all_by_label("Signal trace")
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    trace.unwrap().click();
    settle(&mut h);
    assert!(
        h.query_by_label(&format!("Sheet {PARTS}")).is_none(),
        "the trace shows"
    );
    h.get_by_label("Nets page").click();
    settle(&mut h);
    let now = selected(&h);
    assert!(before.iter().any(|own| now.contains(own)), "{now:?}");
}

#[test]
fn a_bus_and_its_entry_list_the_nets_as_links() {
    let mut h = with_inspector(BUS, BUS, sheets_view);
    for kind in [DrawnKind::Bus, DrawnKind::BusEntry] {
        h.run_steps(20);
        pick(&mut h, BUS, is_drawn(kind));
        says(&h, &["Nets in the bus ("]);
    }
    let link = h
        .query_all_by_label("/C0")
        .next()
        .expect("a net of the bus");
    link.click();
    settle(&mut h);
    let names = selected(&h);
    assert!(names.len() == 1 && names[0].ends_with("/C0"), "{names:?}");
}

#[test]
fn a_label_leads_to_the_others_of_its_name_and_a_text_to_the_parts_it_names() {
    let root = "draw-57_repeated_circuit";
    let mut h = with_inspector(REPEATED, "Switch A", sheets_view);
    pick(&mut h, "Switch A", is(ItemKind::Label, "/Switch A/BASE"));
    says(
        &h,
        &["local, for its sheet", "Same name (5)", "another net:"],
    );

    let mut h = with_inspector(REPEATED, root, sheets_view);
    let drawing = drawing(&h, root);
    let texts = drawing.items().iter().filter_map(|i| i.drawn.as_ref());
    let mut texts = texts
        .filter(|d| d.at.kind() == DrawnKind::Text)
        .map(|d| d.at);
    let about = |at: &DrawnAt| matches!(at, DrawnAt::Text(i) if drawing.geometry().texts[*i].text.text.contains("R204"));
    let text = texts.find(about).expect("a text names R204");
    pick(&mut h, root, |i| {
        i.drawn.as_ref().is_some_and(|d| d.at == text)
    });
    says(&h, &["Names (2)"]);
    h.get_by_label("R204").click();
    settle(&mut h);
    let names = selected(&h);
    assert!(names[0].ends_with("/R204"), "{names:?}");
}

#[test]
fn a_sheet_symbol_its_pin_and_the_title_block() {
    let root = "draw-57_repeated_circuit";
    let mut h = with_inspector(REPEATED, root, sheets_view);
    pick(&mut h, root, is_drawn(DrawnKind::SheetPin));
    says(&h, &["Net outside", "Net inside", "Direction"]);
    h.run_steps(20);
    pick(&mut h, root, is_drawn(DrawnKind::Title));
    says(&h, &["1 of 7", "Paper", "Revision"]);
    h.run_steps(20);
    pick(&mut h, root, is(ItemKind::Sheet, "Switch A"));
    says(&h, &["/Switch A/", "2 of 7", "Sheet pins (2)", "Parts (6)"]);
}
