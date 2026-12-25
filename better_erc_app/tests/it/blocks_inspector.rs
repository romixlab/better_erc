//! The section of a harness in the inspector (VIEW-61): a net alone, a star, the levels and the net on a linked board.

use crate::support::{app, options, schematic, settle};
use better_erc::workspace::query::{
    BlockDiagram, BlockOptions, Harness as Bundle, HarnessKind, Level,
};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::Request;
use better_erc_app::views::{BlocksFilter, BlocksView};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const ENABLES: &str = "io-3_enable_pulls";

type App = Harness<'static, BetterErcApp>;

/// The page with the inspector at this level, and what it shows
fn page(design: &str, level: Level) -> (App, BlockDiagram) {
    let view = || Layout::tabs_of(vec![Box::<BlocksView>::default()]);
    let mut options = options(vec![schematic(design)], view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    let filter = BlocksFilter {
        level,
        ..BlocksFilter::default()
    };
    session.apply([
        Request::ShowPage(Page::Blocks),
        Request::Filter(scope.clone(), filter.into()),
    ]);
    settle(&mut h);
    let options = BlockOptions {
        level,
        ..BlockOptions::default()
    };
    let diagram = session
        .workspace()
        .select(&scope)
        .blocks(&options)
        .remove(0);
    (h, diagram)
}

fn select(h: &mut App, harness: &Bundle) {
    h.state()
        .session()
        .apply([Request::Select(harness.items())]);
    settle(h);
}

#[test]
fn a_harness_of_one_net_shows_beside_the_net() {
    let (mut h, diagram) = page(ENABLES, Level::Parts);
    let mut harnesses = diagram.harnesses.iter();
    let enable = harnesses.find(|h| h.lines[0].net.name.ends_with("EN_NO_PULL"));
    select(&mut h, enable.unwrap());
    h.get_by_label("harness · Signals");
    h.get_by_label("Nets (1)");
}

#[test]
fn harnesses_with_the_same_nets_are_told_apart_by_their_blocks() {
    let (mut h, diagram) = page(SENSORS, Level::Parts);
    let buses = || {
        diagram
            .harnesses
            .iter()
            .filter(|h| h.kind == HarnessKind::I2c)
    };
    let same = |bus: &Bundle| buses().filter(|h| h.items() == bus.items()).count();
    let star = buses().max_by_key(|bus| same(bus)).unwrap();
    let count = same(star);
    assert!(count > 1);
    select(&mut h, star);
    h.get_by_label("harness · I2C");
    h.get_by_label(&format!("Between ({count})"));
    h.get_by_label("Nets (2)");
}

#[test]
fn a_link_shows_the_net_on_both_boards() {
    let (mut h, diagram) = page(LINKED, Level::Functions);
    let mut harnesses = diagram.harnesses.iter();
    let link = harnesses.find(|h| h.kind == HarnessKind::Link).unwrap();
    let first = &link.lines[0];
    let far = first.far.as_ref().unwrap();
    select(&mut h, link);
    h.get_by_label("harness · Board link");
    for net in [&first.net, far] {
        let board = format!("on {}", net.item.board.name);
        assert!(h.query_all_by_label(&board).count() > 0, "{board}");
    }
}

#[test]
fn a_line_shows_the_level_at_its_blocks() {
    let (mut h, diagram) = page(LINKED, Level::Functions);
    let has_level = |h: &&Bundle| {
        let mut lines = h.lines.iter();
        h.kind == HarnessKind::I2c && lines.any(|l| l.a_volts == [3.3] || l.b_volts == [3.3])
    };
    let bus = diagram.harnesses.iter().find(has_level).unwrap();
    select(&mut h, bus);
    assert!(h.query_all_by_label("3.3 V").count() > 0);
}

#[test]
fn a_bus_over_a_link_shows_its_pins_on_both_boards() {
    let (mut h, diagram) = page(LINKED, Level::Functions);
    let mut buses = diagram.harnesses.iter();
    let bus = buses.find(|h| h.kind == HarnessKind::I2c).unwrap();
    let count = diagram
        .harnesses
        .iter()
        .filter(|h| h.kind == bus.kind && h.items() == bus.items())
        .count();
    assert_eq!(count, 2, "a bus on each board");
    select(&mut h, bus);
    h.get_by_label("Between (2)");
    assert!(h.query_all_by_label("on sensor").count() > 0);
}

#[test]
fn a_line_of_several_harnesses_shows_each() {
    let (mut h, diagram) = page(SENSORS, Level::Sheets);
    let buses = diagram.harnesses.iter();
    let buses: Vec<&Bundle> = buses.filter(|h| h.kind == HarnessKind::I2c).collect();
    assert_eq!(buses.len(), 2);
    let items = buses.iter().flat_map(|b| b.items()).collect();
    h.state().session().apply([Request::Select(items)]);
    settle(&mut h);
    for bus in buses {
        assert!(h.query_all_by_label(&bus.name).count() > 0, "{}", bus.name);
    }
    assert_eq!(h.query_all_by_label("harness · I2C").count(), 2);
}
