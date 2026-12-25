//! The tree, the sheet it opens, and a design without drawings.

use super::{REPEATED, canvas, click, open, page, place, selected, sheet};
use crate::support::{app, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::kicad::settings::ChosenTheme;
use better_erc_app::session::Request;
use better_erc_app::session::SheetTheme;
use egui::vec2;
use egui_kittest::kittest::Queryable;
use std::path::Path;
use std::time::{Duration, Instant};

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(60);

#[test]
fn the_page_shows_the_root_sheet_and_the_tree() {
    let mut h = page(schematic(REPEATED));
    for name in ["Switch A", "Ladder B", "Clamp B"] {
        assert!(h.query_all_by_label(name).next().is_some(), "no {name}");
    }
    h.snapshot("sheets");
}

/// The parts of the second place have references of their own: the picture shows R601
#[test]
fn a_click_in_the_tree_shows_that_place_of_the_file() {
    let mut h = sheet(REPEATED, "Clamp A");
    h.get_by_label("Sheet Clamp A");
    open(&mut h, "Clamp B");
    h.get_by_label("Sheet Clamp B");
    h.snapshot("sheets_second_place");
}

/// The colour of the paper on the screen, at the bottom left of the canvas
fn paper(h: &mut super::App, sheet: &str) -> [u8; 3] {
    let at = canvas(h, sheet).left_bottom() + vec2(5.0, -5.0);
    let at = at * h.ctx.pixels_per_point();
    let image = h.render().expect("a GPU or its emulation");
    let [r, g, b, _] = image.get_pixel(at.x as u32, at.y as u32).0;
    [r, g, b]
}

#[test]
fn the_setting_picks_the_colours_of_kicad_or_of_the_app() {
    let mut h = page(schematic(REPEATED));
    h.ctx.set_theme(egui::Theme::Dark);
    let root = Path::new(REPEATED).file_name().unwrap().to_str().unwrap();
    assert_eq!(
        paper(&mut h, root),
        [245, 244, 239],
        "KiCad's default theme"
    );

    h.get_by_label("Settings…").click();
    settle(&mut h);
    let mut pages = h.get_all_by_label("Sheet colours");
    pages.next().expect("the page of the settings").click();
    drop(pages);
    settle(&mut h);
    h.get_by_label("App colours").click();
    settle(&mut h);
    h.get_by_label("Settings…").click();
    settle(&mut h);
    let dark = paper(&mut h, root);
    assert!(dark.iter().all(|c| *c < 60), "{dark:?}");
}

/// Another theme chosen in KiCad while the app is open
#[test]
fn the_sheet_follows_the_theme_of_kicad() {
    let settings = tempfile::tempdir().unwrap();
    let choose = |name: &str| {
        let text = format!(r#"{{"appearance": {{"color_theme": "{name}"}}}}"#);
        std::fs::write(settings.path().join("eeschema.json"), text).unwrap();
    };
    choose("_builtin_default");
    let mut options = options(vec![schematic(REPEATED)], super::sheets_view);
    options.session.sheet_theme = SheetTheme::Settings(vec![settings.path().to_owned()]);
    let mut h = app(options);
    let root = Path::new(REPEATED).file_name().unwrap().to_str().unwrap();
    assert_eq!(paper(&mut h, root), [245, 244, 239]);

    choose("_builtin_classic");
    let since = Instant::now();
    while paper(&mut h, root) != [255, 255, 255] {
        assert!(since.elapsed() < HANG, "the change is not seen");
        settle(&mut h);
    }
}

/// A theme that KiCad names and that cannot be read is told over the sheet
#[test]
fn a_theme_that_is_not_there_says_so() {
    let mut options = options(vec![schematic(REPEATED)], super::sheets_view);
    let why = "KiCad's colour theme night is not used";
    options.session.sheet_theme = SheetTheme::Fixed(ChosenTheme {
        problem: Some(why.into()),
        ..ChosenTheme::default()
    });
    let h = app(options);
    assert!(
        super::texts(&h).iter().any(|t| t == why),
        "{:?}",
        super::texts(&h)
    );
}

#[test]
fn a_sheet_shows_in_the_light_theme() {
    let mut h = page(schematic(REPEATED));
    h.ctx.set_theme(egui::Theme::Light);
    open(&mut h, "Clamp A");
    h.snapshot("sheets_light");
}

/// Selects a part as another page does it
fn select_elsewhere(h: &mut super::App, part: &str) {
    let session = h.state().session().clone();
    let on = session.workspace().select(&session.focus().scope);
    let parts = on.parts();
    let found = parts.iter().find(|p| p.part.name == part);
    let item = found
        .unwrap_or_else(|| panic!("no {part}"))
        .part
        .item
        .clone();
    session.apply([Request::Select(vec![item])]);
    settle(h);
}

#[test]
fn a_selection_made_elsewhere_opens_its_sheet_once() {
    let mut h = sheet(REPEATED, "Clamp A");
    select_elsewhere(&mut h, "R601");
    h.get_by_label("Sheet Clamp B");
    // The selection stays, and so does the sheet chosen after it
    open(&mut h, "Clamp A");
    h.get_by_label("Sheet Clamp A");
    assert!(selected(&h)[0].ends_with("/R601"));
    // The same part selected again is a new wish to see it
    select_elsewhere(&mut h, "R601");
    h.get_by_label("Sheet Clamp B");
}

/// The sheet symbol stands for a sheet that is not the shown one
#[test]
fn a_click_on_a_sheet_symbol_stays_on_the_sheet() {
    let root = "draw-57_repeated_circuit";
    let mut h = page(schematic(REPEATED));
    let at = place(&h, root, (ItemKind::Sheet, "Clamp B"));
    click(&mut h, at);
    settle(&mut h);
    assert_eq!(selected(&h).len(), 1);
    h.get_by_label(&format!("Sheet {root}"));
}

#[test]
fn a_design_without_drawings_says_so() {
    let netlist = "../erc_kicad/tests/fixtures/hierarchy.kicad10.net";
    let h = page(Path::new(env!("CARGO_MANIFEST_DIR")).join(netlist));
    h.get_by_label("There is no drawing to show");
}
