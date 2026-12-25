//! The Blocks view on test schematics.

use crate::support::{app, options, schematic, settle};
use better_erc::workspace::query::{BlockOptions, HarnessKind, Level};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::Request;
use better_erc_app::views::{BlocksFilter, BlocksView};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// Four sheets with a bus between them
const SHEETS: &str = "wire-16_bus_members/wire-16_bus_members";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

type App = Harness<'static, BetterErcApp>;

fn blocks(design: &str) -> App {
    let view = || Layout::tabs_of(vec![Box::<BlocksView>::default()]);
    app(options(vec![schematic(design)], view))
}

fn filter(h: &mut App, filter: BlocksFilter) {
    let session = h.state().session().clone();
    session.apply([Request::Filter(session.focus().scope, filter.into())]);
    settle(h);
}

#[test]
fn the_sheets_are_blocks() {
    let mut h = blocks(SHEETS);
    h.snapshot("view_blocks_sheets");
}

#[test]
fn linked_boards_are_frames() {
    let mut h = blocks(LINKED);
    let level = Level::Functions;
    filter(
        &mut h,
        BlocksFilter {
            level,
            ..BlocksFilter::default()
        },
    );
    h.snapshot("view_blocks_linked");
}

#[test]
fn a_block_opens_in_place_and_closes() {
    let mut h = blocks(SHEETS);
    h.get_by_label("MCU").click();
    settle(&mut h);
    assert!(!h.state().session().focus().selection.is_empty());
    h.get_by_label("Open block").click();
    settle(&mut h);
    let open = |h: &App| {
        let session = h.state().session();
        let filter = session.filters(&session.focus().scope).blocks;
        filter.unwrap_or_default().open.len()
    };
    assert_eq!(open(&h), 1);
    h.get_by_label("Close block").click();
    settle(&mut h);
    assert_eq!(open(&h), 0);
}

/// The page with its panel and the inspector
fn page(design: &str) -> App {
    let view = || Layout::tabs_of(vec![Box::<BlocksView>::default()]);
    let mut options = options(vec![schematic(design)], view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.state().session().apply([Request::ShowPage(Page::Blocks)]);
    settle(&mut h);
    h
}

fn shown(h: &App) -> BlocksFilter {
    let session = h.state().session();
    let filter = session.filters(&session.focus().scope).blocks;
    filter.unwrap_or_default()
}

#[test]
fn the_panel_chooses_the_level_and_draws_the_supplies() {
    let mut h = page(LINKED);
    h.get_by_label("Functions").click();
    settle(&mut h);
    assert_eq!(shown(&h).level, Level::Functions);
    h.get_by_label("Supply").click();
    settle(&mut h);
    assert!(shown(&h).shown.supply_lines);
    h.snapshot("blocks_panel");
    h.get_by_label("Connectors").click();
    settle(&mut h);
    h.get_by_label("Clear the page's filter: Connectors");
}

#[test]
fn a_harness_shows_in_the_inspector_with_both_ends() {
    let mut h = page(LINKED);
    h.get_by_label("Functions").click();
    settle(&mut h);
    let session = h.state().session().clone();
    let on = session.workspace().select(&session.focus().scope);
    let options = BlockOptions {
        level: Level::Functions,
        ..BlockOptions::default()
    };
    let diagrams = on.blocks(&options);
    let harnesses = diagrams[0].harnesses.iter();
    let mut buses = harnesses.filter(|h| h.kind == HarnessKind::I2c);
    session.apply([Request::Select(buses.next().unwrap().items())]);
    settle(&mut h);
    h.get_by_label("harness · I2C");
    h.get_by_label("Nets (2)");
}
