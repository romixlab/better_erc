//! What changed since the older revision (VIEW-56). A kind is told by its line and its sign as well as by its colour:
//! new is solid with a plus, changed is dashed with a zigzag, gone is dotted with a minus. What is gone is drawn faint
//! where it was.

use super::{AROUND, Overlay, Showing, rounded};
use crate::views::sheets::changes::{Change, Kind, Place, SheetMarks};
use crate::views::sheets::inks::{Inks, paint};
use crate::views::sheets::picture;
use crate::views::sheets::scene::SheetScene;
use crate::views::sheets::shapes::{boxed, point, polyline};
use better_erc::model::geometry::{Segment, SheetGeometry};
use egui::Color32;
use paint_list::kurbo::{Affine, BezPath, Point, Rect, Vec2};
use paint_list::{Fragment, Item, Level, Op, Stroke};
use std::sync::Arc;

/// How much of a thing that is gone shows
const FAINT: f32 = 0.5;
/// How much of the line along a wire or a pin shows: the wire under it stays legible
const OVER: f32 = 0.5;
/// The width of the line along a wire or a pin, nanometres
const ALONG: f64 = 800_000.0;
/// The dashes of a changed and the dots of a gone thing with their gaps, in line widths
type Dashes = [[f64; 2]; 2];
const FRAME: Dashes = [[4.0, 2.0], [1.0, 1.5]];
/// Short enough for the stub of a pin, 2.54 mm or half of it
const STUB: Dashes = [[0.9, 0.5], [0.3, 0.4]];
/// Half the size of a sign, nanometres
const SIGN: f64 = 800_000.0;

pub(super) struct Changes;

/// The marks of a sheet: the same while they are the same answer
pub(super) struct Key(Option<Arc<SheetMarks>>);

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Overlay for Changes {
    const NAME: &'static str = "changes";
    type Key = Key;

    fn key(on: &Showing<'_>) -> Self::Key {
        Key(on.changes.cloned())
    }

    fn build(Key(marks): &Self::Key, scene: &SheetScene) -> Vec<Item> {
        let Some(marks) = marks else {
            return Vec::new();
        };
        let gone = faint(&marks.gone, &scene.inks);
        let marks = marks.changes.iter().flat_map(|c| mark(c, &scene.inks));
        gone.into_iter().chain(marks).collect()
    }
}

/// What is gone, all of it as one item, so that lines over each other are not darker
fn faint(gone: &SheetGeometry, inks: &Inks) -> Option<Item> {
    if *gone == SheetGeometry::default() {
        return None;
    }
    // Without a font there is no sheet to draw over: its own picture needs the same one
    let items = picture::loose(gone, inks).ok()?;
    let level = Level {
        px_from: 0.0,
        items,
    };
    Some(Item::new(Op::Place {
        fragment: Arc::new(Fragment::new(vec![level])),
        transform: Affine::IDENTITY,
        opacity: FAINT,
    }))
}

/// The frames and lines of a change, with a sign at each frame, else one at its longest line
fn mark(change: &Change, inks: &Inks) -> Vec<Item> {
    let ink = match change.kind {
        Kind::New => inks.added,
        Kind::Changed => inks.changed,
        Kind::Gone => inks.gone,
    };
    let mut items = Vec::new();
    let mut signs = Vec::new();
    let mut longest: Option<Segment> = None;
    for place in &change.places {
        match place {
            Place::Around(r) => {
                let r = boxed(*r).inflate(AROUND, AROUND);
                let line = line(change.kind, AROUND / 2.0, FRAME);
                items.push(Item::stroke(rounded(r), line, paint(ink)));
                // The marks of findings are at the other corner
                signs.push(r.origin());
            }
            Place::Along(piece) => {
                let ink = paint(ink.gamma_multiply(OVER));
                let along = polyline(&[piece.a, piece.b]);
                items.push(Item::stroke(along, line(change.kind, ALONG, STUB), ink));
                if longest.is_none_or(|l| l.len() < piece.len()) {
                    longest = Some(*piece);
                }
            }
        }
    }
    if let Some(piece) = longest.filter(|_| signs.is_empty()) {
        // Beside the line, away from a finding's mark
        signs.push(point(piece.a).midpoint(point(piece.b)) + Vec2::new(-SIGN, SIGN));
    }
    let signs = signs.into_iter();
    items.extend(signs.flat_map(|at| sign(change.kind, at, (ink, inks.paper))));
    items
}

fn line(kind: Kind, width: f64, [changed, gone]: Dashes) -> Stroke {
    let line = Stroke::new(width);
    match kind {
        Kind::New => line,
        Kind::Changed => line.dashed(changed),
        Kind::Gone => line.dashed(gone),
    }
}

/// A filled square with the sign of a kind in the paper's colour
fn sign(kind: Kind, centre: Point, (ink, paper): (Color32, Color32)) -> Vec<Item> {
    let at = |x: f64, y: f64| centre + Vec2::new(x, y) * SIGN;
    let square = Rect::from_center_size(centre, (2.0 * SIGN, 2.0 * SIGN));
    let mut path = BezPath::new();
    let mut draw = |points: &[Point]| {
        path.move_to(points[0]);
        for p in &points[1..] {
            path.line_to(*p);
        }
    };
    let across = [at(-0.55, 0.0), at(0.55, 0.0)];
    match kind {
        Kind::New => {
            draw(&across);
            draw(&[at(0.0, -0.55), at(0.0, 0.55)]);
        }
        Kind::Changed => draw(&[at(-0.6, 0.3), at(-0.2, -0.3), at(0.2, 0.3), at(0.6, -0.3)]),
        Kind::Gone => draw(&across),
    }
    vec![
        Item::fill(square, paint(ink)),
        Item::stroke(path, Stroke::new(0.25 * SIGN), paint(paper)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::inks;
    use better_erc::model::Pt;
    use better_erc::model::geometry::Rect as Frame;

    fn change(kind: Kind, places: Vec<Place>) -> Change {
        Change {
            kind,
            name: "R1".into(),
            what: Vec::new(),
            places,
            around: Vec::new(),
        }
    }

    /// The dashes of the first line, and the points of the sign
    fn look(kind: Kind) -> (Vec<f64>, usize) {
        let frame = Frame::of(Pt::new(0, 0), Pt::new(5_000_000, 5_000_000));
        let change = change(kind, vec![Place::Around(frame)]);
        let items = mark(&change, &inks(egui::Theme::Dark));
        let strokes: Vec<_> = items
            .iter()
            .filter_map(|i| match i.op() {
                Op::Stroke { path, stroke, .. } => Some((stroke.dashes.clone(), path)),
                _ => None,
            })
            .collect();
        let [(dashes, _), (_, sign)] = &strokes[..] else {
            panic!("{} lines", strokes.len());
        };
        (dashes.clone(), sign.elements().len())
    }

    #[test]
    fn kinds_differ_without_their_colour() {
        let [new, changed, gone] = [Kind::New, Kind::Changed, Kind::Gone].map(look);
        assert!(new.0 != changed.0 && changed.0 != gone.0 && new.0 != gone.0);
        assert!(new.1 != gone.1 && changed.1 != gone.1);
    }

    #[test]
    fn a_short_pin_shows_the_dashes_of_its_kind() {
        let stub = Segment::new(Pt::new(0, 0), Pt::new(1_270_000, 0));
        let gaps = |kind| {
            let items = mark(
                &change(kind, vec![Place::Along(stub)]),
                &inks(egui::Theme::Dark),
            );
            let Op::Stroke { stroke, .. } = items[0].op() else {
                panic!("the line comes first");
            };
            let period = stroke.width * stroke.dashes.iter().sum::<f64>();
            match stroke.dashes.is_empty() {
                true => 0,
                false => (stub.len() as f64 / period) as usize,
            }
        };
        assert_eq!([Kind::New, Kind::Changed, Kind::Gone].map(gaps), [0, 1, 2]);
    }

    #[test]
    fn lines_get_one_sign_and_nothing_gone_draws_nothing() {
        let line = |x: i64| Place::Along(Segment::new(Pt::new(0, 0), Pt::new(x, 0)));
        let inks = inks(egui::Theme::Dark);
        let items = mark(&change(Kind::New, vec![line(10), line(20)]), &inks);
        let fills = items.iter().filter(|i| matches!(i.op(), Op::Fill { .. }));
        assert_eq!(fills.count(), 1);
        assert!(faint(&SheetGeometry::default(), &inks).is_none());
    }
}
