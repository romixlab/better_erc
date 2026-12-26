//! The dialog of the facts about a board (CFG-15), and what the Findings view says of a lowered finding.

use crate::support::{app, copy_with, no_views, options, settle, settle_until};
use better_erc::checks::project_file::stated_facts::{Stage, StatedFacts};
use better_erc_app::BetterErcApp;
use better_erc_app::views::FindingsView;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

const DESIGN: &str = "io-10_connector_inputs";

type App = Harness<'static, BetterErcApp>;

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn stated(h: &App) -> StatedFacts {
    let workspace = h.state().session().workspace();
    let snapshot = workspace.snapshot(&workspace.projects()[0].name).unwrap();
    let file = snapshot.project_file.as_ref();
    file.map(|f| f.config.intent.facts()).unwrap_or_default()
}

#[test]
fn the_facts_are_written_to_the_project_file() {
    let (path, file) = copy_with(DESIGN, "facts-dialog", "");
    let mut h = app(options(vec![path], no_views));
    let name = h.state().session().workspace().projects()[0]
        .name
        .to_string();
    h.get_by_label(&name).click_secondary();
    h.run();
    click(&mut h, "Board facts…");
    click(&mut h, "Study");
    click(&mut h, "Yes");
    click(&mut h, "USB");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| {
        stated(h).stage == Some(Stage::Study)
    });
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "[intent]\nstage = \"study\"\nhost_board = true\npower = [\"usb\"]\n"
    );
}

#[test]
fn the_findings_view_counts_the_lowered_findings() {
    let facts = "[intent]\nhost_board = true\n";
    let (path, _) = copy_with(DESIGN, "facts-findings", facts);
    let layout = || Layout::tabs_of(vec![Box::<FindingsView>::default()]);
    let h = app(options(vec![path], layout));
    let count = "2 toned down by host_board = true";
    assert_eq!(h.query_all_by_label_contains(count).count(), 1);
}
