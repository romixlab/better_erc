//! What a sheet is drawn with beside its circuit: the project's drawing sheet template (`VIEW-58`), read through the importer.

use base64::Engine;
use erc_kicad::KicadImporter;
use erc_kicad::wks::{SheetPage, lay};
use erc_model::drawing_sheet::{LaidItem, TemplateOrigin};
use erc_model::geometry::SheetGeometry;
use erc_model::{ImportOptions, Importer, MemFiles, Source};

const TEMPLATE: &str = r#"(kicad_wks (version 20231118) (setup (left_margin 5) (right_margin 5) (top_margin 5) (bottom_margin 5))
    (line (start 1 1 ltcorner) (end 1 1 rtcorner)) (tbtext "Board ${BOARD}" (pos 50 10 rbcorner)))"#;

/// The root sheet of a project with this drawing sheet name and these embedded files
fn sheet(named: &str, embedded: &str) -> SheetGeometry {
    let project = format!(
        r#"{{"schematic": {{"page_layout_descr_file": "{named}"}}, "text_variables": {{"BOARD": "Seven"}}}}"#
    );
    let schematic = format!(
        r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0") (uuid "a") (paper "A4")
          {embedded})"#
    );
    let files = MemFiles::default()
        .with("p.kicad_pro", project)
        .with("p.kicad_sch", schematic);
    let source = Source::new("p.kicad_pro", &files);
    let imported = KicadImporter.import(&source, &ImportOptions::default());
    let mut board = imported.unwrap().design.boards.remove(0);
    board.geometry.take().unwrap().sheets.remove(0)
}

fn embedded(name: &str, file: &str) -> String {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let packed = compress_to_vec(file.as_bytes(), CompressionLevel::Fastest);
    let data = base64::engine::general_purpose::STANDARD.encode(packed);
    format!(r#"(embedded_files (file (name "{name}") (type worksheet) (data |{data}|)))"#)
}

#[test]
fn a_sheet_names_the_template_embedded_in_the_root() {
    let sheet = sheet(
        "kicad-embed://own.kicad_wks",
        &embedded("own.kicad_wks", TEMPLATE),
    );
    let template = sheet.template.unwrap();
    assert_eq!(template.problem, None);
    assert_eq!(
        template.origin,
        TemplateOrigin::Embedded("own.kicad_wks".into())
    );
    let page = SheetPage {
        paper_size: sheet.paper_size,
        variables: vec![("BOARD".into(), "Seven".into())],
        ..SheetPage::default()
    };
    let laid = lay(&template, &page);
    let [LaidItem::Line { a, b, width }, LaidItem::Text { text, .. }] = &laid.items[..] else {
        panic!("{laid:?}");
    };
    assert_eq!(
        (a.x, a.y, b.x, *width),
        (6_000_000, 6_000_000, 291_000_000, 150_000)
    );
    assert_eq!(
        (text.text.as_str(), text.at.x, text.at.y),
        ("Board Seven", 242_000_000, 195_000_000)
    );
}

#[test]
fn a_template_that_is_not_there_is_kicads_with_the_reason() {
    let template = sheet("kicad-embed://gone.kicad_wks", "").template.unwrap();
    assert_eq!(template.sheet, erc_kicad::wks::built_in());
    assert!(
        template
            .problem
            .as_ref()
            .unwrap()
            .contains("gone.kicad_wks")
    );
}
