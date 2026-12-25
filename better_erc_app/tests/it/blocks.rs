//! The Blocks view on test schematics.

use crate::support::{app, options, schematic, settle};
use better_erc::workspace::query::Level;
use better_erc_app::BetterErcApp;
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
