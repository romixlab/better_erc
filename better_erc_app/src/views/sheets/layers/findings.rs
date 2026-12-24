//! The marks of the findings: the sign of the severity, whose shape tells it without the colour.

use super::{Overlay, Showing};
use crate::views::sheets::inks::paint;
use crate::views::sheets::marks::Mark;
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::shapes::boxed;
use better_erc::checks::Severity;
use paint_list::kurbo::{BezPath, Circle, Line, Point, Vec2};
use paint_list::{Item, Stroke};
use std::sync::Arc;

/// The width of a sign's lines, in halves of its size
const LINE: f64 = 0.2;

pub(super) struct Findings;

impl Overlay for Findings {
    const NAME: &'static str = "findings";
    type Key = Arc<[Mark]>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(on.marks)
    }

    fn build(key: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        key.iter().flat_map(|mark| sign(mark, scene)).collect()
    }
}

/// The sign of a mark, in the shapes the Findings page has. What is empty there has the paper in it here, so that the
/// lines under it do not cross it.
fn sign(mark: &Mark, scene: &SheetScene) -> Vec<Item> {
    let ink = paint(scene.inks.severity(mark.severity));
    let paper = paint(scene.inks.paper);
    let room = boxed(mark.rect);
    let (centre, r) = (room.center(), room.width() / 2.0);
    let at = |x: f64, y: f64| centre + Vec2::new(x * r, y * r);
    let line =
        |a: Point, b: Point, colour| Item::stroke(Line::new(a, b), Stroke::new(LINE * r), colour);
    match mark.severity {
        // A filled disc with a cross
        Severity::Error => vec![
            Item::fill(Circle::new(centre, r), ink),
            line(at(-0.38, -0.38), at(0.38, 0.38), paper),
            line(at(-0.38, 0.38), at(0.38, -0.38), paper),
        ],
        // A filled triangle with an exclamation mark
        Severity::Warning => {
            let corners = [at(0.0, -0.95), at(1.0, 0.85), at(-1.0, 0.85)];
            vec![
                Item::fill(closed(corners), ink),
                line(at(0.0, -0.35), at(0.0, 0.25), paper),
                line(at(0.0, 0.45), at(0.0, 0.68), paper),
            ]
        }
        // An empty diamond
        Severity::Suggestion => {
            let corners = [at(0.0, -0.9), at(0.9, 0.0), at(0.0, 0.9), at(-0.9, 0.0)];
            let diamond = closed(corners);
            vec![
                Item::fill(diamond.clone(), paper),
                Item::stroke(diamond, Stroke::new(LINE * r), ink),
            ]
        }
        // A ring with an i
        Severity::Info => {
            let ring = Circle::new(centre, r * 0.88);
            vec![
                Item::fill(ring, paper),
                Item::stroke(ring, Stroke::new(LINE * r), ink),
                line(at(0.0, -0.1), at(0.0, 0.45), ink),
                line(at(0.0, -0.48), at(0.0, -0.28), ink),
            ]
        }
    }
}

fn closed<const N: usize>(corners: [Point; N]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(corners[0]);
    corners[1..].iter().for_each(|c| path.line_to(*c));
    path.close_path();
    path
}
