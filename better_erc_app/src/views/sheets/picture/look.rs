//! Symbols, pins and markup as `kicad-cli sch export svg` of KiCad 10.0 draws `tests/fixtures/symbol_look.kicad_sch`
//! (`VIEW-13`): `U1` with every kind of library graphic, `U2` the same turned and not fitted, `U3` as `U1`,
//! labels and a rule area.

use super::tests::compare;
use crate::views::sheets::inks::{Inks, paint};
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::support::of_file;
use better_erc::kicad::settings::ChosenTheme;
use better_erc::model::geometry::ThemeKey;
use egui::Theme;
use paint_list::kurbo::{Affine, Rect};
use paint_list::{Color, Item, Op};
use std::path::Path;
use std::sync::Arc;
use ve_theme::Tokens;

const NM: f64 = 1e6;

fn scene() -> SheetScene {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/symbol_look.kicad_sch");
    let drawing = of_file(&file, "symbol_look", |on, sheet| on.sheet(sheet));
    let theme = ChosenTheme::default().theme;
    let inks = Inks::from_theme(&theme, &Tokens::for_theme(Theme::Light));
    SheetScene::new(drawing.expect("a drawing"), inks)
}

/// All that is drawn with what is placed taken apart, the most detailed version of each, on the sheet
fn flat(items: &[Item], to: Affine, out: &mut Vec<Item>) {
    for item in items {
        match item.op().clone() {
            Op::Place {
                fragment,
                transform,
                ..
            } => flat(fragment.at_size(f64::INFINITY), to * transform, out),
            Op::Stroke {
                path,
                mut stroke,
                colour,
            } => {
                stroke.width *= (to.determinant()).abs().sqrt();
                out.push(Item::stroke(to * path, stroke, colour));
            }
            Op::Fill { path, rule, colour } => out.push(Item::new(Op::Fill {
                path: to * path,
                rule,
                colour,
            })),
            Op::Text {
                block,
                transform,
                colour,
            } => out.push(Item::text(block, to * transform, colour)),
            op => out.push(Item::new(op)),
        }
    }
}

fn all(scene: &SheetScene) -> Vec<Item> {
    let mut out = Vec::new();
    flat(scene.picture.items(), Affine::IDENTITY, &mut out);
    out
}

/// The lines of a colour: the box of each without its width, the width, whether it has dashes; millimetres
fn lines(items: &[Item], of: Color) -> Vec<(Rect, f64, bool)> {
    let lines = items.iter().filter_map(|i| match i.op() {
        Op::Stroke { stroke, colour, .. } if *colour == of => {
            let half = stroke.width / 2.0;
            let r = i.bounds().inflate(-half, -half);
            let r = Rect::new(r.x0 / NM, r.y0 / NM, r.x1 / NM, r.y1 / NM);
            Some((r, stroke.width / NM, !stroke.dashes.is_empty()))
        }
        _ => None,
    });
    lines.collect()
}

fn is_near(a: Rect, b: Rect, by: f64) -> bool {
    let apart = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
    apart.iter().all(|d| d.abs() < by)
}

#[test]
fn a_sheet_looks_as_in_kicad() {
    let scene = scene();
    let shown = Rect::new(5.0 * NM, 12.0 * NM, 105.0 * NM, 82.0 * NM);
    compare(&scene, shown, 1400, "sheet_symbol_look");
}

#[test]
fn library_graphics_have_their_own_width_and_colour() {
    let scene = scene();
    let items = all(&scene);
    let own = lines(&items, Color::from_rgba8(10, 120, 220, 255));
    // The arc of U1, that of U2 a quarter turned, and that of U3 which is as U1
    let expected = [
        Rect::new(28.0, 28.0, 32.0, 29.0),
        Rect::new(78.0, 28.0, 79.0, 32.0),
        Rect::new(43.0, 58.0, 47.0, 59.0),
    ];
    assert_eq!(own.len(), 3, "{own:?}");
    for ((r, width, is_dashed), expected) in own.iter().zip(expected) {
        assert!(is_near(*r, expected, 0.001), "{r:?}");
        assert!((width - 0.5).abs() < 1e-9 && *is_dashed);
    }
    let body = paint(scene.inks.body);
    let widths = |near: Rect| {
        let all = lines(&items, body);
        let near = all.into_iter().filter(|(r, ..)| is_near(*r, near, 0.01));
        near.map(|(_, width, _)| width).collect::<Vec<_>>()
    };
    let close = |found: Vec<f64>, width: f64| found.len() == 1 && (found[0] - width).abs() < 1e-6;
    assert!(close(widths(Rect::new(22.38, 22.38, 37.62, 37.62)), 0.254));
    assert!(close(widths(Rect::new(28.5, 24.5, 31.5, 27.5)), 0.1524));
    // The black box has a width below 0: no line
    let square = Rect::new(33.0, 34.0, 35.0, 36.0);
    assert!(widths(square).is_empty());
    let is_filled = items.iter().any(|i| {
        let r = i.bounds();
        let r = Rect::new(r.x0 / NM, r.y0 / NM, r.x1 / NM, r.y1 / NM);
        matches!(i.op(), Op::Fill { colour, .. } if *colour == body) && is_near(r, square, 1e-6)
    });
    assert!(is_filled, "the box filled in the colour of its line");
}

#[test]
fn a_part_that_is_not_fitted_has_a_cross_where_kicad_has_it() {
    let scene = scene();
    let crosses = lines(&all(&scene), paint(scene.inks.not_fitted));
    let [(r, width, _)] = crosses[..] else {
        panic!("{crosses:?}");
    };
    let kicad = Rect::new(70.5765, 20.5765, 89.4235, 39.4235);
    assert!(is_near(r, kicad, 0.001), "{r:?}");
    assert!((width - 0.4572).abs() < 1e-9);
}

#[test]
fn a_rule_area_is_drawn_closed_in_its_style() {
    let scene = scene();
    let red = ChosenTheme::default().theme.colour(ThemeKey::RuleArea);
    assert!(red.is_some_and(|c| (c.r, c.g, c.b) == (255, 0, 0)));
    let areas = lines(&all(&scene), paint(scene.inks.rule_area));
    let [(r, _, is_dashed)] = areas[..] else {
        panic!("{areas:?}");
    };
    assert!(is_dashed && is_near(r, Rect::new(60.0, 60.0, 90.0, 80.0), 1e-6));
}

/// The names with a bar: pins, labels, a free text and a field
#[test]
fn names_have_their_bar_over_the_letters() {
    let scene = scene();
    let items = all(&scene);
    let is_flat = |r: &Rect| r.height() < 1e-6;
    let bars = |of| lines(&items, paint(of)).into_iter().map(|(r, ..)| r);
    let inks = &scene.inks;
    // By KiCad's SVG; the letters of the app's font have another width
    for (what, colour, x, y) in [
        ("~{RESET}", inks.pin_name, 23.5, 23.8),
        ("~{VAL}", inks.value, 43.4, 38.95),
        (
            "~{LOCAL}_{a}",
            inks.label(better_erc::model::LabelKind::Local),
            10.1,
            57.9,
        ),
        ("note ~{BAR} x^{2}", inks.note, 17.0, 76.9),
    ] {
        let found: Vec<Rect> = bars(colour).filter(is_flat).collect();
        let is_there = |r: &Rect| (r.x0 - x).abs() < 1.0 && (r.y0 - y).abs() < 0.3;
        assert!(found.iter().any(is_there), "{what}: {found:?}");
    }
}

#[test]
fn symbols_with_the_same_look_share_a_fragment_and_others_do_not() {
    let scene = scene();
    let placed = scene.picture.items().iter().filter_map(|i| match i.op() {
        Op::Place { fragment, .. } if fragment.bounds().width() > 10.0 * NM => {
            Some(Arc::as_ptr(fragment))
        }
        _ => None,
    });
    let [u1, u2, u3] = placed.collect::<Vec<_>>()[..] else {
        panic!("not three symbols");
    };
    assert_ne!(u1, u2, "one is turned");
    assert_eq!(u1, u3, "drawn alike");
}
