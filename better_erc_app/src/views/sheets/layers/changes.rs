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
        let marks = marks_of(&marks.changes, &scene.inks);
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

/// The frames and lines of the changes. A change has a sign at each of its frames, else one beside its longest line.
/// The signs are over all lines.
fn marks_of(changes: &[Change], inks: &Inks) -> Vec<Item> {
    let mut items = Vec::new();
    let mut signs = Vec::new();
    // What the sign of a line must not cover
    let mut taken = Vec::new();
    let mut lines = Vec::new();
    for change in changes {
        let mut is_framed = false;
        let mut longest: Option<Segment> = None;
        for place in &change.places {
            match place {
                Place::Around(r) => {
                    let r = boxed(*r).inflate(AROUND, AROUND);
                    let line = line(change.kind, AROUND / 2.0, FRAME);
                    let ink = paint(ink(change.kind, inks));
                    items.push(Item::stroke(rounded(r), line, ink));
                    // The marks of findings are at the other corner. It stays out of the box, or it would cover the
                    // first letter of a label.
                    let at = r.origin() + Vec2::new(1.0, 1.0) * (AROUND - SIGN);
                    taken.extend([r, square(at)]);
                    signs.push((change.kind, at));
                    is_framed = true;
                }
                Place::Along(piece) => {
                    let ink = paint(ink(change.kind, inks).gamma_multiply(OVER));
                    let along = polyline(&[piece.a, piece.b]);
                    items.push(Item::stroke(along, line(change.kind, ALONG, STUB), ink));
                    if longest.is_none_or(|l| l.len() < piece.len()) {
                        longest = Some(*piece);
                    }
                }
            }
        }
        lines.extend(longest.filter(|_| !is_framed).map(|l| (change.kind, l)));
    }
    for (kind, line) in lines {
        let at = beside(line, &taken);
        taken.push(square(at));
        signs.push((kind, at));
    }
    let signs = signs.into_iter();
    items.extend(signs.flat_map(|(kind, at)| sign(kind, at, (ink(kind, inks), inks.paper))));
    items
}

fn ink(kind: Kind, inks: &Inks) -> Color32 {
    match kind {
        Kind::New => inks.added,
        Kind::Changed => inks.changed,
        Kind::Gone => inks.gone,
    }
}

/// The middle of a sign beside a line: left of it or below, near its middle, or the next such place that is free
fn beside(line: Segment, taken: &[Rect]) -> Point {
    let (a, b) = (point(line.a), point(line.b));
    let off = if line.a.y == line.b.y {
        Vec2::new(0.0, SIGN + ALONG / 2.0)
    } else {
        Vec2::new(-SIGN - ALONG / 2.0, 0.0)
    };
    let places = [0.5, 0.25, 0.75].map(|part| a.lerp(b, part));
    let mut free = places.into_iter().flat_map(|at| [at + off, at - off]);
    let is_free = |at: &Point| {
        let own = square(*at);
        !taken.iter().any(|t| {
            let common = own.intersect(*t);
            common.width() > 0.0 && common.height() > 0.0
        })
    };
    // On a sheet so full that no place is free a sign over another is better than none
    free.find(is_free).unwrap_or(places[0] + off)
}

/// The ground of a sign
fn square(centre: Point) -> Rect {
    Rect::from_center_size(centre, (2.0 * SIGN, 2.0 * SIGN))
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
        Item::fill(square(centre), paint(ink)),
        Item::stroke(path, Stroke::new(0.25 * SIGN), paint(paper)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::changes::since;
    use crate::views::sheets::support::{inks, of_sheet};
    use better_erc::model::Pt;
    use better_erc::model::geometry::Rect as Frame;
    use paint_list::{Layer, View};
    use paint_vello::Cpu;
    use std::path::Path;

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
        let items = marks_of(&[change], &inks(egui::Theme::Dark));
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

    /// A value, a pin and a net class that changed, a part with its wires that is new and one that is gone, beside a
    /// part that is as it was
    #[test]
    fn the_marks_of_each_kind_in_both_themes() {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sheet_changes");
        let was = Path::new(fixtures).join("was.kicad_sch");
        let (drawing, marks) = of_sheet(&format!("{fixtures}/now"), "now", |on, sheet| {
            (on.sheet(sheet).unwrap(), since(on, sheet, was))
        });
        let mut names: Vec<_> = marks.changes.iter().map(Change::title).collect();
        names.sort_unstable();
        let expected = [
            "Changed: R2",
            "Changed: U1",
            "Changed: label VAL_B",
            "Changed: net /CLK",
            "Gone: R4",
            "Gone: label OLD_A",
            "Gone: label OLD_B",
            "Gone: wire of /OLD_A",
            "Gone: wire of /OLD_B",
            "New: R3",
            "New: label NEW_A",
            "New: label NEW_B",
            "New: wire of /NEW_A",
            "New: wire of /NEW_B",
        ];
        assert_eq!(names, expected);
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let scene = SheetScene::new(drawing.clone(), inks(theme));
            let over = Layer::new(Changes::build(&Key(Some(Arc::clone(&marks))), &scene));
            let shown = scene.bounds();
            let size = (1430, 1100);
            let to_px = Affine::scale(f64::from(size.0) / shown.width())
                * Affine::translate(-shown.origin().to_vec2());
            let view = View::new(size, to_px);
            let ground = paint(scene.inks.ground);
            let drawn = Cpu::new().picture(&view, ground, &[&scene.picture, &over]);
            let pixels = drawn.unwrap().rgba;
            let picture = image::RgbaImage::from_raw(size.0.into(), size.1.into(), pixels);
            let name = format!("sheet_changes_{theme:?}").to_lowercase();
            egui_kittest::image_snapshot(&picture.unwrap(), name);
        }
    }

    #[test]
    fn a_short_pin_shows_the_dashes_of_its_kind() {
        let stub = Segment::new(Pt::new(0, 0), Pt::new(1_270_000, 0));
        let gaps = |kind| {
            let items = marks_of(
                &[change(kind, vec![Place::Along(stub)])],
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
    fn the_sign_of_a_line_leaves_the_other_marks_free() {
        let line = Segment::new(Pt::new(0, 0), Pt::new(0, 8_000_000));
        let first = beside(line, &[]);
        assert_eq!(first, Point::new(-SIGN - ALONG / 2.0, 4_000_000.0));
        let far = square(Point::new(20_000_000.0, 0.0));
        assert_eq!(beside(line, &[far]), first);
        let moved = beside(line, &[square(first)]);
        assert_eq!(moved, Point::new(-first.x, first.y));
        // No place is free
        let all = Rect::new(-1e9, -1e9, 1e9, 1e9);
        assert_eq!(beside(line, &[all]), first);
    }

    #[test]
    fn lines_get_one_sign_and_nothing_gone_draws_nothing() {
        let line = |x: i64| Place::Along(Segment::new(Pt::new(0, 0), Pt::new(x, 0)));
        let inks = inks(egui::Theme::Dark);
        let items = marks_of(&[change(Kind::New, vec![line(10), line(20)])], &inks);
        let fills = items.iter().filter(|i| matches!(i.op(), Op::Fill { .. }));
        assert_eq!(fills.count(), 1);
        assert!(faint(&SheetGeometry::default(), &inks).is_none());
    }
}
