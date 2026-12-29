//! What lies over a sheet, a layer and a file each. The sheet's own picture is not drawn again when one of them
//! changes.
//!
//! The order from the back to the front is that of [`Layers::paint`]: the glow of the nets with power and the charge that
//! moves along them, what has no power, what changed, the selected net, the findings, the selection, the hover, and what
//! the tool in use is about to do.

mod changes;
mod charge;
mod findings;
mod glow;
mod hover;
mod net;
mod power;
mod powered;
mod preview;
mod selection;

use super::changes::SheetMarks;
use super::marks::Mark;
use super::scene::SheetScene;
use crate::session::{Focus, Session};
use better_erc::edit::Preview;
use better_erc::workspace::query::SheetItem;
use better_erc::workspace::{ItemRef, Scope};
use egui::{Color32, Painter};
use paint_canvas::Sight;
use paint_list::kurbo::{BezPath, Rect, Shape};
use paint_list::{Color, Item, Layer, Stroke};
use std::sync::Arc;

pub(super) use powered::{Powered, settings};

/// What the layers are made of in this frame
pub(super) struct Showing<'a> {
    /// To ask for what a layer needs beside the rest: an answer goes into the layer's key
    pub(super) session: &'a Session,
    pub(super) scope: &'a Scope,
    pub(super) scene: &'a Arc<SheetScene>,
    pub(super) focus: &'a Focus,
    pub(super) marks: &'a Arc<[Mark]>,
    /// What changed on the sheet; `None` while that is not shown or not known
    pub(super) changes: Option<&'a Arc<SheetMarks>>,
    pub(super) preview: &'a Preview,
    /// The nets with power
    pub(super) powered: &'a Powered,
}

/// A layer over the sheet
trait Overlay {
    /// Its texture's name, its own among the layers of a canvas
    const NAME: &'static str;
    /// All it is made of beside the scene. While the key is equal the layer is not built again, so it must be cheap to
    /// make and to compare: it is made in every frame.
    type Key: PartialEq;

    fn key(on: &Showing<'_>) -> Self::Key;

    /// The layer in nanometres on the sheet, in the colours of [`SheetScene::inks`]; empty where there is nothing to
    /// show, which costs no texture
    fn build(key: &Self::Key, scene: &SheetScene) -> Vec<Item>;
}

/// A layer kept while its scene and its key stay
struct Kept<O: Overlay>(Option<(Arc<SheetScene>, O::Key, Arc<Layer>)>);

impl<O: Overlay> Default for Kept<O> {
    fn default() -> Self {
        Kept(None)
    }
}

impl<O: Overlay> Kept<O> {
    fn paint(&mut self, painter: &Painter, sight: &Sight, on: &Showing<'_>) {
        let key = O::key(on);
        let kept = self.0.take();
        let kept = kept.filter(|(scene, k, _)| Arc::ptr_eq(scene, on.scene) && *k == key);
        let (_, _, layer) = self.0.insert(kept.unwrap_or_else(|| {
            let layer = Arc::new(Layer::new(O::build(&key, on.scene)));
            (Arc::clone(on.scene), key, layer)
        }));
        sight.paint(painter, O::NAME, layer, Color::TRANSPARENT);
    }
}

/// All the layers over a sheet
#[derive(Default)]
pub(super) struct Layers {
    glow: Kept<glow::Glow>,
    power: Kept<power::Power>,
    changes: Kept<changes::Changes>,
    net: Kept<net::SelectedNet>,
    findings: Kept<findings::Findings>,
    selection: Kept<selection::Selection>,
    hover: Kept<hover::Hover>,
    preview: Kept<preview::ToolPreview>,
}

impl Layers {
    pub(super) fn paint(&mut self, painter: &Painter, sight: &Sight, on: &Showing<'_>) {
        self.glow.paint(painter, sight, on);
        charge::paint(painter, sight, on);
        self.power.paint(painter, sight, on);
        self.changes.paint(painter, sight, on);
        self.net.paint(painter, sight, on);
        self.findings.paint(painter, sight, on);
        self.selection.paint(painter, sight, on);
        self.hover.paint(painter, sight, on);
        self.preview.paint(painter, sight, on);
    }
}

/// Why a layer has nothing to go by, for a notice over the sheet
pub(super) fn failure(session: &Session, scope: &Scope) -> Option<String> {
    let why = power::failure(session, scope)?;
    Some(format!("It is not known which parts have power. {why}"))
}

/// Why one of `items` is grey or has a dotted frame, a whole line
pub(super) fn reason(session: &Session, scope: &Scope, items: &[ItemRef]) -> Option<String> {
    power::reason(session, scope, items)
}

/// How far the outline of an item is from it, nanometres
const AROUND: f64 = 400_000.0;

/// How strongly an item is lit
#[derive(Clone, Copy, Debug)]
struct Look {
    colour: Color32,
    /// The line around it is at least this wide, pixels
    px: f64,
    /// How much of the colour lies over the item itself, from 0 to 1; what is under it stays legible
    wash: f32,
}

/// How far the wash of a line goes to each side of it, nanometres and at least pixels
const WASH: (f64, f64) = (500_000.0, 4.0);

/// A box lit in a look: a line around it, and the wash in it
fn lit_box(rect: better_erc::model::geometry::Rect, look: Look) -> Vec<Item> {
    let around = super::shapes::boxed(rect).inflate(AROUND, AROUND);
    let line = Stroke {
        px_min: look.px,
        ..Stroke::new(AROUND)
    };
    let mut out = washed(look, |ink| Item::fill(rounded(around), ink));
    out.push(Item::stroke(
        rounded(around),
        line,
        super::inks::paint(look.colour),
    ));
    out
}

/// Lines lit in a look, with the wash on both sides of them
fn lit_lines(lines: &[better_erc::model::geometry::Segment], look: Look) -> Vec<Item> {
    let (width, px) = WASH;
    let wide = Stroke {
        px_min: 2.0 * px,
        ..Stroke::new(2.0 * width)
    };
    let mut path = BezPath::new();
    for line in lines {
        path.move_to(super::shapes::point(line.a));
        path.line_to(super::shapes::point(line.b));
    }
    let mut out = washed(look, |ink| Item::stroke(path.clone(), wide, ink));
    let thin = Stroke {
        px_min: look.px,
        ..Stroke::new(AROUND)
    };
    out.push(Item::stroke(path, thin, super::inks::paint(look.colour)));
    out
}

/// The wash of a look; nothing where it has none
fn washed(look: Look, item: impl FnOnce(Color) -> Item) -> Vec<Item> {
    let ink = super::inks::paint(look.colour.gamma_multiply(look.wash));
    (look.wash > 0.0).then(|| item(ink)).into_iter().collect()
}

/// An item lit: a line along a wire or a pin, a box around anything else. The line is at least `px` pixels wide.
fn lit(item: &SheetItem, px: f64, colour: Color32) -> Item {
    let width = Stroke {
        px_min: px,
        ..Stroke::new(AROUND)
    };
    let ink = super::inks::paint(colour);
    match item.line {
        Some(line) => {
            let ends = [line.a, line.b];
            Item::stroke(super::shapes::polyline(&ends), width, ink)
        }
        None => {
            let around = super::shapes::boxed(item.rect).inflate(AROUND, AROUND);
            Item::stroke(rounded(around), width, ink)
        }
    }
}

fn rounded(r: Rect) -> impl Shape {
    r.to_rounded_rect(AROUND)
}
