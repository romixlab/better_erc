//! The marks of the findings.

use super::{App, PARTS, REPEATED, canvas, click, drawing, page, selected, sheet, texts};
use crate::support::{copy, settle};
use better_erc::Severity;
use better_erc::analysis::scene::ItemKind;
use better_erc::kicad::settings::ChosenTheme;
use better_erc::model::geometry::ThemeKey;
use better_erc::workspace::query::FindingRow;
use better_erc::workspace::{FindingFilter, GroupBy};
use egui::{Color32, Event, Pos2, vec2};
use paint_list::kurbo::Point;
use std::collections::BTreeSet;
use ve_theme::contrast::{AA_TEXT, ensure_contrast};
use ve_theme::{Tokens, Tone};

/// Two pairs of pull-ups on one bus, R501 to R504, and a second bus with R509 to R511
const PULL_UPS: &str = "I2C-2";
const MM: f64 = 1e6;

/// The findings with a subject of this name (`R501`) that nobody waived, the worst first
fn findings_on(h: &App, subject: &str) -> Vec<FindingRow> {
    let session = h.state().session();
    let on = session.workspace().select(&session.focus().scope);
    let groups = on.findings(&FindingFilter::default(), GroupBy::Severity);
    let rows = groups.into_iter().flat_map(|g| g.findings);
    rows.filter(|r| r.subjects.iter().any(|s| s.name == subject))
        .collect()
}

/// A place in the mark of a part of [`PARTS`]
fn mark(h: &App, part: &str, at: (f64, f64)) -> Pos2 {
    mark_on(h, PARTS, part, at)
}

/// A place in the mark of a part, 2 mm wide at the top right corner of its body, or of its highest field where the
/// symbol has no graphics. `x` and `y` are from the mark's middle, in halves of its size.
fn mark_on(h: &App, sheet: &str, part: &str, (x, y): (f64, f64)) -> Pos2 {
    let drawing = drawing(h, sheet);
    let of_kind = |kind: ItemKind| {
        let items = drawing.items().iter();
        let boxes = items.filter(move |i| i.kind == kind && i.name == part);
        boxes.map(|i| i.rect).min_by_key(|r| (r.min.y, r.min.x))
    };
    let at = of_kind(ItemKind::Body).or_else(|| of_kind(ItemKind::Field));
    let at = at.unwrap_or_else(|| panic!("no {part} on {sheet}"));
    let (right, top) = (at.max.x as f64, at.min.y as f64);
    let at = Point::new(right + (0.5 + x) * MM, top + (y - 0.5) * MM);
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    sight.to_screen(at)
}

/// What the page says while the pointer is at a place
fn hovered(h: &mut App, at: Pos2) -> String {
    h.hover_at(at);
    settle(h);
    texts(h).join("\n")
}

#[test]
fn a_mark_has_the_colour_of_the_severity() {
    let mut h = sheet(PARTS, PARTS);
    assert_eq!(findings_on(&h, "R501")[0].severity, Severity::Warning);
    let at = mark(&h, "R501", (0.0, 0.0));
    h.event(Event::PointerMoved(at));
    for _ in 0..3 {
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 100.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        });
        settle(&mut h);
    }
    // Away from the mark, whose text would lie on it
    let aside = canvas(&h, PARTS).right_bottom() - vec2(5.0, 5.0);
    h.hover_at(aside);
    settle(&mut h);

    // In the triangle, beside its exclamation mark
    let at = mark(&h, "R501", (-0.45, 0.6)) * h.ctx.pixels_per_point();
    let image = h.render().expect("a GPU or its emulation");
    let [r, g, b, _] = image.get_pixel(at.x as u32, at.y as u32).0;
    // On the paper of KiCad's default theme
    let theme = ChosenTheme::default().theme;
    let paper = theme.colour(ThemeKey::Background).unwrap();
    let paper = Color32::from_rgb(paper.r, paper.g, paper.b);
    let tokens = Tokens::of(&h.ctx, h.ctx.theme());
    let warning = ensure_contrast(Tone::Warn.ink(&tokens), paper, Color32::BLACK, AA_TEXT);
    let is_near = |a: u8, b: u8| a.abs_diff(b) <= 3;
    assert!(
        is_near(r, warning.r()) && is_near(g, warning.g()) && is_near(b, warning.b()),
        "{:?} is not {warning:?}",
        Color32::from_rgb(r, g, b)
    );
}

#[test]
fn the_pointer_on_a_mark_shows_what_the_finding_says() {
    let mut h = sheet(PARTS, PARTS);
    let rows = findings_on(&h, "R501");
    let row = rows.iter().find(|r| r.check == PULL_UPS).unwrap();
    let says = format!("{PULL_UPS}: {}", row.message);
    let aside = canvas(&h, PARTS).right_bottom() - vec2(5.0, 5.0);
    assert!(!hovered(&mut h, aside).contains(&says));
    let at = mark(&h, "R501", (0.0, 0.0));
    let said = hovered(&mut h, at);
    assert!(said.contains(&says), "no {says:?} in {said}");
}

#[test]
fn a_mark_names_every_finding_on_its_item() {
    let mut h = sheet(PARTS, PARTS);
    let rows = findings_on(&h, "U503");
    assert!(rows.len() > 1, "{rows:?}");
    let at = mark(&h, "U503", (0.0, 0.0));
    let said = hovered(&mut h, at);
    for row in rows {
        let says = format!("{}: {}", row.check, row.message);
        assert!(said.contains(&says), "no {says:?} in {said}");
    }
}

#[test]
fn a_click_on_a_mark_selects_what_the_findings_are_about() {
    let mut h = sheet(PARTS, PARTS);
    let rows = findings_on(&h, "R501");
    let about = rows.iter().flat_map(|r| &r.subjects);
    let about: BTreeSet<String> = about.map(|s| s.item.to_string()).collect();
    assert!(about.len() > 1, "{about:?}");
    let at = mark(&h, "R501", (0.0, 0.0));
    click(&mut h, at);
    settle(&mut h);
    assert_eq!(BTreeSet::from_iter(selected(&h)), about);
}

#[test]
fn a_waived_finding_has_no_mark() {
    let h = sheet(PARTS, PARTS);
    let rows = findings_on(&h, "R501");
    let row = rows.iter().find(|r| r.check == PULL_UPS).unwrap();
    // A TOML string is quoted as a Rust one
    let waiver = format!(
        "[[waiver]]\nfingerprint = {:?}\nwho = \"Jane Doe\"\ndate = 2026-11-01\nreason = \"One pair is not fitted\"\n",
        row.fingerprint
    );
    let mut h = page(copy(PARTS, "sheets_waived_mark", &waiver));
    let left = findings_on(&h, "R501");
    assert!(left.iter().all(|r| r.check != PULL_UPS), "{left:?}");
    let at = mark(&h, "R501", (0.0, 0.0));
    assert!(!hovered(&mut h, at).contains(PULL_UPS));
    // The other bus has its mark still
    let at = mark(&h, "R509", (0.0, 0.0));
    assert!(hovered(&mut h, at).contains(PULL_UPS));
}

#[test]
fn a_mark_on_the_second_sheet_of_a_file_selects_the_part_of_that_sheet() {
    let mut h = sheet(REPEATED, "Clamp B");
    // The check names R502, which stands there on Clamp A
    let at = mark_on(&h, "Clamp B", "R602", (0.0, 0.0));
    let said = hovered(&mut h, at);
    assert!(said.contains("DRAW-56: R502"), "{said}");
    assert!(said.contains("as on /Clamp A/"), "{said}");
    click(&mut h, at);
    settle(&mut h);
    let selected = selected(&h);
    assert!(
        selected.iter().any(|i| i.ends_with("/R602")),
        "{selected:?}"
    );
    assert!(
        !selected.iter().any(|i| i.ends_with("/R502")),
        "{selected:?}"
    );
}
