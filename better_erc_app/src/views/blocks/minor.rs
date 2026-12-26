//! The harnesses of little weight, painted over the diagram from box to box while one of the boxes is selected or
//! under the pointer. They are no edges of the diagram: those would lay it out again at each selection.

use egui::{Align2, Painter, Pos2, Rect, Stroke, Vec2};
use erc_diagram::{BlockPicture, Minor, Reach};
use std::collections::{BTreeMap, HashMap};
use ve_diagram::{Arrow, DiagramView, NodeId};
use ve_graph::canvas::distance_to_line;
use ve_theme::Tokens;

/// How far from a line the pointer still is on it, screen points
const HIT: f32 = 5.0;
/// Between two lines that join the same boxes, screen points
const GAP: f32 = 8.0;
/// Where on a line its name is, from the near box to the far one
const NAME_AT: f32 = 0.7;
/// The length of an arrow head, screen points
const ARROW: f32 = 8.0;

/// A line on the screen
pub(super) struct Strand {
    /// Into [`BlockPicture::minor`]
    pub minor: usize,
    /// How much of it shows, 0 to 1
    alpha: f32,
    from: Pos2,
    to: Pos2,
    /// Where its name is
    name: Pos2,
}

/// The lines for `reaches`, each with how much of it shows, on a canvas at `area`
pub(super) fn strands(
    picture: &BlockPicture,
    view: &DiagramView,
    area: Rect,
    reaches: impl Iterator<Item = (Reach, f32)>,
) -> Vec<Strand> {
    let mut reaches = reaches.peekable();
    let Some(layout) = view.layout().filter(|_| reaches.peek().is_some()) else {
        return Vec::new();
    };
    let camera = view.camera();
    let on_screen = |rect: Rect| {
        let at = |p| camera.to_screen(area, p);
        Rect::from_min_max(at(rect.min), at(rect.max))
    };
    let nodes = layout.nodes().map(|(id, rect)| (id, on_screen(rect)));
    let boxes: HashMap<&NodeId, Rect> = nodes.collect();
    let mut beside: BTreeMap<[&NodeId; 2], usize> = BTreeMap::new();
    let mut out = Vec::new();
    for (reach, alpha) in reaches {
        let line = &picture.minor()[reach.minor];
        let (Some(a), Some(b)) = (boxes.get(&line.from), boxes.get(&line.to)) else {
            continue;
        };
        let is_ordered = line.from <= line.to;
        let pair = match is_ordered {
            true => [&line.from, &line.to],
            false => [&line.to, &line.from],
        };
        let count = beside.entry(pair).or_default();
        let side = if is_ordered { 1.0 } else { -1.0 };
        let way = (b.center() - a.center()).normalized();
        let aside = way.rot90() * side * GAP * *count as f32;
        *count += 1;
        let from = border(*a, b.center()) + aside;
        let to = border(*b, a.center()) + aside;
        let along = match reach.is_from {
            true => NAME_AT,
            false => 1.0 - NAME_AT,
        };
        out.push(Strand {
            minor: reach.minor,
            alpha,
            from,
            to,
            name: from.lerp(to, along),
        });
    }
    out
}

/// Where the way from the middle of a box to `to` leaves it
fn border(rect: Rect, to: Pos2) -> Pos2 {
    let way = to - rect.center();
    let half = rect.size() / 2.0;
    // One of the two is endless for a way along an axis
    let share = (half.x / way.x.abs()).min(half.y / way.y.abs());
    if share.is_finite() {
        rect.center() + way * share.min(1.0)
    } else {
        rect.center()
    }
}

/// The line under the pointer
pub(super) fn hit(strands: &[Strand], at: Pos2) -> Option<usize> {
    let far = |s: &Strand| distance_to_line(&[s.from, s.to], at);
    let near = strands.iter().filter(|s| far(s) <= HIT);
    let nearest = near.min_by(|a, b| far(a).total_cmp(&far(b)));
    nearest.map(|s| s.minor)
}

/// Paints the lines, then their names; `marked` is the selected one
pub(super) fn paint(
    painter: &Painter,
    tokens: &Tokens,
    minor: &[Minor],
    strands: &[Strand],
    marked: Option<usize>,
) {
    for strand in strands {
        let line = &minor[strand.minor];
        let ends = [strand.from, strand.to];
        if marked == Some(strand.minor) {
            let halo = Stroke::new(line.width + 4.0, tokens.colors.primary);
            painter.line_segment(ends, halo);
        }
        let ink = line.color.gamma_multiply(strand.alpha);
        painter.line_segment(ends, Stroke::new(line.width, ink));
        let way = (strand.to - strand.from).normalized();
        if matches!(line.arrow, Arrow::To | Arrow::Both) {
            arrow(painter, strand.to, way, ink);
        }
        if matches!(line.arrow, Arrow::From | Arrow::Both) {
            arrow(painter, strand.from, -way, ink);
        }
    }
    for strand in strands {
        let line = &minor[strand.minor];
        let ink = tokens.colors.text.gamma_multiply(strand.alpha);
        let font = tokens.type_scale.caption.font_id();
        let text = painter.layout_no_wrap(line.name.clone(), font, ink);
        let place = Align2::CENTER_CENTER.anchor_size(strand.name, text.size());
        let ground = tokens.colors.bg.gamma_multiply(0.85 * strand.alpha);
        painter.rect_filled(place.expand2(Vec2::new(3.0, 1.0)), 2.0, ground);
        painter.galley(place.min, text, ink);
    }
}

fn arrow(painter: &Painter, tip: Pos2, way: Vec2, ink: egui::Color32) {
    let back = tip - way * ARROW;
    let half = way.rot90() * ARROW / 2.5;
    let points = vec![tip, back + half, back - half];
    painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
}
