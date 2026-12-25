//! From the files of a project and of KiCad's settings to pixels: the drawing sheet template and the colour theme
//! (`VIEW-58`, `VIEW-59`). All files are made here.

use super::bitmaps::tests::png;
use crate::views::sheets::inks::{Inks, paint};
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::support::of_file;
use base64::Engine;
use better_erc::kicad::settings::{ChosenTheme, theme_in};
use better_erc::model::drawing_sheet::LaidItem;
use egui::{Color32, Theme};
use paint_list::kurbo::Affine;
use paint_list::{Item, Op, View};
use paint_vello::{Cpu, Pixels};
use png::ColorType;
use std::fmt::Write;
use std::path::Path;
use ve_theme::Tokens;

/// Pixels per millimetre
const SCALE: u16 = 4;
/// An A4 sheet
const SIZE: (u16, u16) = (297 * SCALE, 210 * SCALE);

/// A line below the top margin, a text at the bottom right, and a picture 10 mm wide in the middle
fn template() -> String {
    let grey = png((10, 10), ColorType::Grayscale, &[90], Some(1000));
    let mut data = String::new();
    for byte in grey {
        write!(data, "{byte:02X} ").unwrap();
    }
    format!(
        r#"(kicad_wks (version 20231118) (generator "pl_editor")
          (setup (textsize 1.5 1.5) (linewidth 0.15) (textlinewidth 0.15)
            (left_margin 5) (right_margin 5) (top_margin 5) (bottom_margin 5))
          (line (start 10 10 ltcorner) (end 10 10 rtcorner) (linewidth 1))
          (tbtext "Board ${{BOARD}}" (pos 60 20 rbcorner) (font (size 8 8)))
          (bitmap (pos 145 100 ltcorner) (scale 1) (pngdata (data "{data}"))))"#
    )
}

/// Writes a project with the template embedded in its schematic, and one wire
fn write_project(dir: &Path, template: &str) {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let packed = compress_to_vec(template.as_bytes(), CompressionLevel::Fastest);
    let data = base64::engine::general_purpose::STANDARD.encode(packed);
    let project = r#"{"schematic": {"page_layout_descr_file": "kicad-embed://own.kicad_wks"},
        "text_variables": {"BOARD": "Seven"}}"#;
    let schematic = format!(
        r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0")
          (uuid "11111111-1111-4111-8111-111111111111") (paper "A4") (lib_symbols)
          (wire (pts (xy 50 60) (xy 100 60)) (stroke (width 1) (type default)) (uuid "22222222-2222-4222-8222-222222222222"))
          (sheet_instances (path "/" (page "1")))
          (embedded_files (file (name "own.kicad_wks") (type worksheet) (data |{data}|))))"#
    );
    std::fs::write(dir.join("p.kicad_pro"), project).unwrap();
    std::fs::write(dir.join("p.kicad_sch"), schematic).unwrap();
}

/// Writes KiCad's settings with a theme of a few keys, and reads them
fn theme(dir: &Path) -> ChosenTheme {
    std::fs::create_dir_all(dir.join("colors")).unwrap();
    let settings = r#"{"appearance": {"color_theme": "night"}}"#;
    std::fs::write(dir.join("eeschema.json"), settings).unwrap();
    let night = r#"{"meta": {"name": "Night"}, "schematic": {"background": "rgb(10, 20, 30)",
        "wire": "rgb(250, 0, 250)", "worksheet": "rgb(0, 200, 200)"}}"#;
    std::fs::write(dir.join("colors/night.json"), night).unwrap();
    theme_in(dir).expect("a chosen theme")
}

fn drawn(scene: &SheetScene) -> Pixels {
    let to_px = Affine::scale(f64::from(SCALE) / 1e6);
    let view = View::new(SIZE, to_px);
    let ground = paint(scene.inks.ground);
    let picture = Cpu::new().picture(&view, ground, &[&scene.picture]);
    picture.unwrap()
}

/// The colour at a place in millimetres
fn at(p: &Pixels, x: usize, y: usize) -> [u8; 3] {
    let scale = usize::from(SCALE);
    let i = (y * scale * usize::from(p.width) + x * scale) * 4;
    p.rgba[i..i + 3].try_into().unwrap()
}

#[test]
fn a_project_shows_its_template_in_the_colours_of_the_kicad_theme() {
    let dir = tempfile::tempdir().unwrap();
    write_project(dir.path(), &template());
    let chosen = theme(&dir.path().join("kicad"));
    assert_eq!(chosen.problem, None);

    let file = dir.path().join("p.kicad_pro");
    let drawing = of_file(&file, "p", |on, sheet| on.sheet(sheet)).expect("a drawing");
    let laid = drawing.drawing_sheet("2026-12-25");
    let is_text = |i: &&LaidItem| matches!(i, LaidItem::Text { .. });
    let Some(LaidItem::Text { text, .. }) = laid.items.iter().find(is_text) else {
        panic!("no text in {laid:?}");
    };
    assert_eq!(text.text, "Board Seven");

    let tokens = Tokens::for_theme(Theme::Light);
    let scene = SheetScene::new(drawing, Inks::from_theme(&chosen.theme, &tokens));
    assert_eq!(scene.problem, None);
    let picture = drawn(&scene);
    assert_eq!(at(&picture, 20, 100), [10, 20, 30], "the paper");
    assert_eq!(at(&picture, 75, 60), [250, 0, 250], "the wire");
    assert_eq!(
        at(&picture, 75, 15),
        [0, 200, 200],
        "the line of the template"
    );
    assert_eq!(at(&picture, 150, 105), [90, 90, 90], "its picture");
    assert_eq!(at(&picture, 157, 105), [10, 20, 30], "beside its picture");

    let worksheet = paint(scene.inks.worksheet);
    let texts = scene.picture.items().iter().filter(|i| match i.op() {
        Op::Text { colour, .. } => *colour == worksheet,
        _ => false,
    });
    let [text_item] = texts.collect::<Vec<_>>()[..] else {
        panic!("not one text in the colour of the drawing sheet");
    };
    let middle = text_item.bounds().center();
    let anchor = (text.bbox.min.x as f64, text.bbox.max.x as f64);
    assert!(anchor.0 < middle.x && middle.x < anchor.1, "{middle:?}");
}

#[test]
fn a_picture_that_cannot_be_drawn_leaves_the_rest_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    // It starts as a PNG file does and then ends
    let broken = r#"(kicad_wks (setup (left_margin 5) (right_margin 5) (top_margin 5) (bottom_margin 5))
        (line (start 10 10 ltcorner) (end 10 10 rtcorner) (linewidth 1))
        (bitmap (pos 9 9 ltcorner) (scale 1) (pngdata (data "89 50 4E 47 0D 0A 1A 0A 00"))))"#;
    write_project(dir.path(), broken);
    let file = dir.path().join("p.kicad_pro");
    let drawing = of_file(&file, "p", |on, sheet| on.sheet(sheet)).expect("a drawing");
    let tokens = Tokens::for_theme(Theme::Light);
    let theme = ChosenTheme::default().theme;
    let scene = SheetScene::new(drawing, Inks::from_theme(&theme, &tokens));
    let problem = scene.problem.as_deref().expect("a reason");
    assert!(problem.contains("does not show"), "{problem}");
    assert_eq!(at(&drawn(&scene), 75, 15), [132, 0, 0], "the line");
}

/// As `kicad-cli` 10 draws it: as high as without the limit
#[test]
fn a_text_with_a_largest_width_is_drawn_narrower_and_as_high() {
    let bounds = |limit: &str| {
        let dir = tempfile::tempdir().unwrap();
        let sheet = format!(
            r#"(kicad_wks (tbtext "A long title" (pos 100 50 ltcorner) (font (size 5 5)) {limit}))"#
        );
        write_project(dir.path(), &sheet);
        let file = dir.path().join("p.kicad_pro");
        let drawing = of_file(&file, "p", |on, sheet| on.sheet(sheet)).expect("a drawing");
        let inks = Inks::from_theme(
            &ChosenTheme::default().theme,
            &Tokens::for_theme(Theme::Light),
        );
        let scene = SheetScene::new(drawing, inks);
        let is_text = |i: &&Item| matches!(i.op(), Op::Text { .. } | Op::Place { .. });
        let text = scene.picture.items().iter().find(is_text);
        text.expect("the text").bounds()
    };
    let (free, narrow) = (bounds(""), bounds("(maxlen 15)"));
    assert!(free.width() > 30e6, "{free:?}");
    assert!(
        narrow.width() < 15.1e6 && narrow.width() > 10e6,
        "{narrow:?}"
    );
    let off = (free.height() - narrow.height()).abs() + (free.x0 - narrow.x0).abs();
    assert!(off < 0.3e6, "{free:?} {narrow:?}");
}

/// The colours that `kicad-cli` 10 gives a junction of buses and one of wires
#[test]
fn a_junction_on_a_bus_has_a_colour_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let line = |kind: &str, y: i32| {
        format!(
            "({kind} (pts (xy 40 {y}) (xy 60 {y})) (stroke (width 0) (type default)))(junction (at 50 {y}))"
        )
    };
    let text = format!(
        r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0")
          (uuid "11111111-1111-4111-8111-111111111111") (paper "A4") (lib_symbols) {} {}
          (sheet_instances (path "/" (page "1"))))"#,
        line("wire", 40),
        line("bus", 80)
    );
    let file = dir.path().join("p.kicad_sch");
    std::fs::write(&file, text).unwrap();
    let drawing = of_file(&file, "p", |on, sheet| on.sheet(sheet)).expect("a drawing");
    let mut inks = Inks::from_theme(
        &ChosenTheme::default().theme,
        &Tokens::for_theme(Theme::Light),
    );
    inks.junction = Color32::from_rgb(1, 2, 3);
    inks.bus_junction = Color32::from_rgb(4, 5, 6);
    let picture = drawn(&SheetScene::new(drawing, inks));
    assert_eq!(at(&picture, 50, 40), [1, 2, 3]);
    assert_eq!(at(&picture, 50, 80), [4, 5, 6]);
}
