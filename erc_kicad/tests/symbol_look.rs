//! The look of library graphics and pin texts on a sheet (`VIEW-13`), read through the importer.

use erc_kicad::KicadImporter;
use erc_model::geometry::{DrawnShape, DrawnSymbol, HAlign, Outline, ShapeFill};
use erc_model::{ImportOptions, Importer, MemFiles, Source};

const SYMBOL: &str = r#"(symbol "L:U" (pin_names (offset 1.016))
    (symbol "U_0_1"
      (rectangle (start -5.08 5.08) (end 5.08 -5.08) (stroke (width 0.254) (type default)) (fill (type background)))
      (arc (start 0 1) (mid 1 0) (end 0 -1) (stroke (width 0) (type dash) (color 1 2 3 1)) (fill (type none)))
      (bezier (pts (xy 0 0) (xy 1 1) (xy 2 1) (xy 3 0)) (stroke (width -1) (type default)) (fill (type outline)))
      (circle (center 1 1) (radius 0.5) (stroke (width 0) (type default)) (fill (type color) (color 9 9 9 1)))
      (text "UP" (at 2 1 900) (effects (font (size 1.27 1.27)) (justify left))))
    (symbol "U_1_1" (pin input line (at -7.62 0 0) (length 2.54)
      (name "~{RST}" (effects (font (size 1 1)))) (number "1" (effects (font (size 0.8 0.8)))))))"#;

/// The symbol as placed on a sheet
fn placed() -> DrawnSymbol {
    let schematic = format!(
        r#"(kicad_sch (version 20250114) (generator "eeschema") (uuid "a") (paper "A4")
          (lib_symbols {SYMBOL})
          (symbol (lib_id "L:U") (at 100 100 0) (unit 1) (uuid "b") (property "Reference" "U1" (at 0 0 0))))"#
    );
    let files = MemFiles::default().with("p.kicad_sch", schematic);
    let source = Source::new("p.kicad_sch", &files);
    let imported = KicadImporter.import(&source, &ImportOptions::default());
    let mut board = imported.unwrap().design.boards.remove(0);
    board
        .geometry
        .take()
        .unwrap()
        .sheets
        .remove(0)
        .symbols
        .remove(0)
}

#[test]
fn library_graphics_keep_their_look() {
    let symbol = placed();
    let [rect, arc, bezier, circle]: &[DrawnShape] = &symbol.graphics else {
        panic!("{:?}", symbol.graphics);
    };
    assert!(
        matches!(rect.outline, Outline::Rect(r) if r.min.x == 94_920_000 && r.max.y == 105_080_000)
    );
    assert_eq!(
        (rect.stroke.width, rect.fill),
        (254_000, ShapeFill::Background)
    );
    // The library's y points up
    assert!(matches!(arc.outline, Outline::Arc { start, .. } if start.y == 99_000_000));
    assert!(arc.stroke.style == "dash" && arc.stroke.colour.is_some());
    assert!(matches!(bezier.outline, Outline::Bezier([_, b, _, _]) if b.y == 99_000_000));
    assert_eq!(
        (bezier.stroke.width, bezier.fill),
        (-1_000_000, ShapeFill::Outline)
    );
    assert!(matches!(
        circle.outline,
        Outline::Circle {
            radius: 500_000,
            ..
        }
    ));
    assert!(matches!(circle.fill, ShapeFill::Colour(c) if c.r == 9));
    let text = &symbol.texts[0].text;
    assert!(text.vertical && text.text == "UP");
    assert_eq!((text.at.x, text.at.y), (102_000_000, 99_000_000));
}

#[test]
fn pin_texts_keep_their_size_and_markup() {
    let symbol = placed();
    let pin = &symbol.pins[0];
    let name = pin.name_text.as_ref().unwrap();
    assert_eq!(
        (name.text.as_str(), name.markup.as_str()),
        ("RST", "~{RST}")
    );
    assert_eq!((name.size.0, name.halign), (1_000_000, HAlign::Left));
    assert_eq!(Some(name.bbox), pin.name_box);
    let number = pin.number_text.as_ref().unwrap();
    assert_eq!((number.text.as_str(), number.markup.as_str()), ("1", ""));
    assert_eq!(
        (number.size.0, Some(number.bbox)),
        (800_000, pin.number_box)
    );
}
