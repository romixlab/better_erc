//! The voltage of a net over linked boards, and of a signal, in the inspector.

use crate::support::{app, options, schematic, settle};
use better_erc::workspace::{Item, ItemRef, Nth};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::PartsView;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

fn parts_view() -> Layout {
    Layout::tabs_of(vec![Box::<PartsView>::default()])
}

/// The app on `design` with the net `name` of its first board in the inspector
fn with_net(design: &str, name: &str) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![schematic(design)], parts_view);
    options.shell = options.shell.slot_panels(false, true);
    let mut h = app(options);
    let workspace = h.state().session().workspace();
    let project = workspace.projects()[0].name.clone();
    let snapshot = workspace.snapshot(&project).unwrap();
    let net = ItemRef {
        project,
        board: Nth::first(&snapshot.design.boards[0].name),
        item: Item::Net(Nth::first(name)),
    };
    h.state().session().apply([Request::Select(vec![net])]);
    settle(&mut h);
    h
}

#[test]
fn a_joined_rail_says_which_member_gives_its_voltage() {
    let case = "rail-3_linked_boards_at_odds";
    let h = with_net(&format!("{case}/{case}"), "/W1");
    h.get_by_label("from the net's name");
    // The members under "Runs over" read `+5V on fan`
    h.get_by_label("fan/+5V");
}

#[test]
fn a_signal_shows_the_level_in_its_name() {
    let h = with_net("../analyses/net-5_voltage_behind_a_word", "/DATA_5V");
    h.get_by_label("net · signal");
    h.get_by_label("from the net's name, as the level of the signal");
}
