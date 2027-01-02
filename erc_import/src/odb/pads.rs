//! The pads of the components: what each layer shows at each pin, put together to one pad of the model

use super::eda::Mounting;
use super::geometry;
use super::symbols::{Piece, Symbol, Turn};
use erc_model::footprint::{deg360, rotate};
use erc_model::layout::{
    FootprintId, Geom, Layer, LayerRole, LayerSet, Pad, PadDetails, Pt, Shape, Side,
};
use std::rc::Rc;

/// How far apart two features may be that are at one place, nm: what rounding to the last digit of an inch file gives
pub(super) const SAME_PLACE_NM: i64 = 2_000;

/// A symbol on a layer
#[derive(Clone, Debug)]
pub(super) struct Look {
    /// The layer by its row in the matrix
    pub row: usize,
    pub symbol: Rc<Symbol>,
    pub at: Pt,
    pub turn: Turn,
}

impl Look {
    /// A point of the symbol on the board
    pub fn place(&self, p: Pt) -> Pt {
        let p = self.turn.of(p);
        Pt::new(self.at.x + p.x, self.at.y + p.y)
    }

    /// The pieces of it on the board; `None` where the symbol is not known
    pub fn pieces(&self) -> Option<Vec<Piece>> {
        let place = |p: Pt| self.place(p);
        let pieces = self.symbol.pieces()?;
        Some(pieces.iter().map(|p| p.placed(&place)).collect())
    }

    /// The smaller side of the box around it, nm
    pub fn width(&self) -> Option<i64> {
        self.symbol.half_size().map(|h| 2 * h.x.min(h.y))
    }

    /// Shapes of the board put into a symbol that lies at `at`
    pub fn drawn(row: usize, at: Pt, pieces: &[Piece]) -> Look {
        let place = |p: Pt| Pt::new(p.x - at.x, p.y - at.y);
        let pieces = pieces.iter().map(|p| p.placed(&place)).collect();
        Look {
            row,
            symbol: Rc::new(Symbol::Drawn(pieces)),
            at,
            turn: Turn::default(),
        }
    }
}

/// A hole at a pin
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bore {
    /// Width and height before it is turned; the same for a round one
    pub size: Pt,
    pub degrees: f64,
    pub is_plated: bool,
}

/// A pin on the board with all that the layers show at it
#[derive(Clone, Debug)]
pub(super) struct Toe {
    pub footprint: usize,
    pub side: Side,
    pub at: Pt,
    pub number: String,
    pub net: Option<String>,
    pub mounting: Mounting,
    pub bore: Option<Bore>,
    pub copper: Vec<Look>,
    /// Openings of the solder mask and of the paste stencil
    pub mask: Vec<Look>,
    pub paste: Vec<Look>,
    /// Rows whose mask is open here in a larger area
    pub open: Vec<usize>,
    pub property: Option<&'static str>,
}

impl Toe {
    /// Whether the pin has copper on a layer of this role
    pub fn reaches(&self, role: LayerRole) -> bool {
        let goes_through = self.bore.is_some() || self.mounting == Mounting::Through;
        goes_through || role.side() == Some(self.side)
    }

    /// The copper that stands for the pad: that on its own side, else the first
    fn face<'t>(&'t self, role: &dyn Fn(usize) -> LayerRole) -> Option<&'t Look> {
        let own = self
            .copper
            .iter()
            .find(|l| role(l.row).side() == Some(self.side));
        own.or(self.copper.first())
    }

    /// Whether the pad has a shape on a layer that is not known
    pub fn is_unclear(&self) -> bool {
        self.copper.iter().any(|l| *l.symbol == Symbol::Unknown)
    }

    /// The pad of the model. `layer` names the layer of a row.
    pub fn pad(&self, layer: &dyn Fn(usize) -> Layer) -> Pad {
        let role = |row| layer(row).role;
        let face = self.face(&role).map(|face| self.merged(face));
        let form = match &face {
            Some(face) => Form::of(face, self.at),
            None => Form::bare(self.bore),
        };
        let mut rows: Vec<usize> = self
            .copper
            .iter()
            .chain(&self.mask)
            .chain(&self.paste)
            .map(|l| l.row)
            .chain(self.open.iter().copied())
            .collect();
        rows.sort_unstable();
        rows.dedup();
        let same = |a: &Look, b: &Look| a.symbol == b.symbol && a.turn == b.turn && a.at == b.at;
        let one_shape = self
            .copper
            .iter()
            .all(|l| face.as_ref().is_some_and(|f| same(f, &self.merged(l))));
        let margin = |openings: &[Look]| margin(face.as_ref()?, openings, self.side, &role);
        let drill = self.bore.map(|bore| {
            let quarters = ((bore.degrees - form.rotation) / 90.0).round() as i64;
            match quarters.rem_euclid(2) {
                0 => bore.size,
                _ => Pt::new(bore.size.y, bore.size.x),
            }
        });
        let kind = match self.bore {
            Some(Bore {
                is_plated: true, ..
            }) => "thru_hole",
            Some(_) => "np_thru_hole",
            None => "smd",
        };
        Pad {
            footprint: FootprintId::from_index(self.footprint),
            number: self.number.clone(),
            kind: kind.into(),
            shape: form.shape.into(),
            at: self.at,
            rotation: form.rotation,
            size: form.size,
            drill,
            layers: rows.into_iter().map(|r| LayerSet::from(layer(r))).collect(),
            net_name: self.net.clone(),
            net: None,
            property: self.property.map(String::from),
            pin_function: None,
            pin_type: None,
            solder_mask_margin: margin(&self.mask),
            solder_paste_margin: margin(&self.paste),
            solder_paste_ratio: None,
            zone_connect: None,
            primitives: form.primitives,
            details: PadDetails {
                padstack: (!one_shape).then(|| "another shape on another layer".into()),
                ..form.details
            },
        }
    }

    /// All copper of the pin on the layer of `look` as one
    fn merged(&self, look: &Look) -> Look {
        let on_layer: Vec<&Look> = self.copper.iter().filter(|l| l.row == look.row).collect();
        if on_layer.len() < 2 {
            return look.clone();
        }
        let pieces = on_layer.iter().filter_map(|l| l.pieces()).flatten();
        Look::drawn(look.row, self.at, &pieces.collect::<Vec<_>>())
    }
}

/// How much larger the one opening on a pad's side is than its copper, both sides the same
fn margin(
    face: &Look,
    openings: &[Look],
    side: Side,
    role: &dyn Fn(usize) -> LayerRole,
) -> Option<i64> {
    let mut own = openings.iter().filter(|l| role(l.row).side() == Some(side));
    let (opening, None) = (own.next()?, own.next()) else {
        return None;
    };
    let quarters = (opening.turn.degrees - face.turn.degrees) / 90.0;
    if quarters.fract().abs() > 1e-6 {
        return None;
    }
    let (copper, open) = (face.symbol.half_size()?, opening.symbol.half_size()?);
    let open = match (quarters.round() as i64).rem_euclid(2) {
        0 => open,
        _ => Pt::new(open.y, open.x),
    };
    let more = Pt::new(open.x - copper.x, open.y - copper.y);
    ((more.x - more.y).abs() <= SAME_PLACE_NM).then_some(more.x)
}

/// The shape of a pad in the words of the model
struct Form {
    shape: &'static str,
    size: Pt,
    rotation: f64,
    primitives: Vec<Shape>,
    details: PadDetails,
}

const CORNER_NAMES: [&str; 4] = ["top_right", "top_left", "bottom_left", "bottom_right"];

impl Form {
    fn plain(shape: &'static str, size: Pt, rotation: f64) -> Form {
        Form {
            shape,
            size,
            rotation,
            primitives: Vec::new(),
            details: PadDetails::default(),
        }
    }

    /// A pin without copper: its hole, or nothing
    fn bare(bore: Option<Bore>) -> Form {
        let Some(bore) = bore else {
            return Form::plain("circle", Pt::new(0, 0), 0.0);
        };
        let is_round = bore.size.x == bore.size.y;
        let shape = if is_round { "circle" } else { "oval" };
        Form::plain(shape, bore.size, deg360(bore.degrees))
    }

    /// The form of the copper `look` of a pad at `at`. What is mirrored becomes a shape of its own, so the form is
    /// only turned.
    fn of(look: &Look, at: Pt) -> Form {
        let symbol = match look.turn.is_mirrored {
            true => look.symbol.mirrored(),
            false => (*look.symbol).clone(),
        };
        let rotation = deg360(look.turn.degrees);
        let ratio = |part: i64, size: Pt| part as f64 / size.x.min(size.y).max(1) as f64;
        let mut out = match &symbol {
            Symbol::Round(d) => Form::plain("circle", Pt::new(*d, *d), rotation),
            Symbol::Rect(size) => Form::plain("rect", *size, rotation),
            Symbol::Oval(size) => Form::plain("oval", *size, rotation),
            Symbol::Rounded {
                size,
                radius,
                corners: [true, true, true, true],
            } => {
                let mut form = Form::plain("roundrect", *size, rotation);
                form.details.roundrect_rratio = Some(ratio(*radius, *size).min(0.5));
                form
            }
            Symbol::Chamfered { size, cut, corners } => {
                let mut form = Form::plain("chamfered_rect", *size, rotation);
                form.details.roundrect_rratio = Some(0.0);
                form.details.chamfer_ratio = Some(ratio(*cut, *size).min(0.5));
                let cut = CORNER_NAMES
                    .iter()
                    .zip(corners)
                    .filter(|(_, is_cut)| **is_cut);
                form.details.chamfer = cut.map(|(name, _)| (*name).to_owned()).collect();
                form
            }
            Symbol::Nothing | Symbol::Unknown => Form::plain("circle", Pt::new(0, 0), 0.0),
            other => Form::custom(&other.pieces().unwrap_or_default(), rotation),
        };
        // From the pin to the middle of the copper, in the frame of the pad
        let off = rotate(Pt::new(look.at.x - at.x, look.at.y - at.y), -rotation);
        if off.x.abs().max(off.y.abs()) > SAME_PLACE_NM {
            let middle = out.details.drill_offset.unwrap_or_default();
            out.details.drill_offset = Some(Pt::new(off.x + middle.x, off.y + middle.y));
        }
        out
    }

    /// A shape made of pieces: the largest circle found in it as the anchor, and the pieces around that
    fn custom(pieces: &[Piece], rotation: f64) -> Form {
        let (middle, radius) = anchor(pieces);
        let place = |p: Pt| Pt::new(p.x - middle.x, p.y - middle.y);
        let primitives = pieces.iter().map(|piece| {
            let piece = piece.placed(&place);
            Shape {
                layer: Layer::new("", LayerRole::Other),
                filled: !matches!(piece.geom, Geom::Line(..)),
                geom: piece.geom,
                width: piece.width,
            }
        });
        Form {
            shape: "custom",
            size: Pt::new(2 * radius, 2 * radius),
            rotation,
            primitives: primitives.collect(),
            details: PadDetails {
                anchor: Some("circle".into()),
                drill_offset: (middle != Pt::new(0, 0)).then_some(middle),
                ..PadDetails::default()
            },
        }
    }
}

/// A point inside the pieces and how far around it is copper: the origin where that is inside, else the deepest of
/// some points that often are
fn anchor(pieces: &[Piece]) -> (Pt, i64) {
    let depth = |p: Pt| {
        let depths = pieces.iter().map(|piece| piece.depth_of(p));
        depths.fold(f64::NEG_INFINITY, f64::max)
    };
    let origin = Pt::new(0, 0);
    if depth(origin) >= 1.0 {
        return (origin, depth(origin).floor() as i64);
    }
    let mut best = (origin, 0.0);
    for p in pieces.iter().flat_map(candidates) {
        let deep = depth(p);
        if deep > best.1 {
            best = (p, deep);
        }
    }
    (best.0, best.1.floor() as i64)
}

/// Places that may be well inside a piece: middles, and for a polygon the middles of cuts through it
fn candidates(piece: &Piece) -> Vec<Pt> {
    /// Cuts through a polygon, each at a height of its own
    const CUTS: i64 = 9;
    match &piece.geom {
        Geom::Line(a, b) => vec![Pt::new((a.x + b.x) / 2, (a.y + b.y) / 2), *a],
        Geom::Circle { center, .. } => vec![*center],
        Geom::Poly(corners) => {
            let heights = corners.iter().map(|p| p.y);
            let (Some(top), Some(bottom)) = (heights.clone().min(), heights.max()) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            for cut in 1..=CUTS {
                let y = top + (bottom - top) * cut / (CUTS + 1);
                let mut crossed = geometry::crossings(corners, y);
                crossed.sort_by(f64::total_cmp);
                out.extend(crossed.as_chunks::<2>().0.iter().map(|[a, b]| {
                    let middle = (a + b) / 2.0;
                    Pt::new(middle.round() as i64, y)
                }));
            }
            out
        }
        _ => Vec::new(),
    }
}

/// Items by their place, to find those near a point or in a box
pub(super) struct Places(Vec<(i64, i64, usize)>);

impl Places {
    pub fn of(points: impl Iterator<Item = Pt>) -> Places {
        let mut all: Vec<(i64, i64, usize)> =
            points.enumerate().map(|(i, p)| (p.x, p.y, i)).collect();
        all.sort_unstable();
        Places(all)
    }

    /// How many are looked at for [`Places::within`]
    pub fn cost(&self, low: Pt, high: Pt) -> usize {
        self.columns(low, high).len()
    }

    fn columns(&self, low: Pt, high: Pt) -> &[(i64, i64, usize)] {
        let first = self.0.partition_point(|(x, _, _)| *x < low.x);
        let end = self.0.partition_point(|(x, _, _)| *x <= high.x);
        self.0.get(first..end).unwrap_or_default()
    }

    /// Those in a box, its edges included
    pub fn within(&self, low: Pt, high: Pt) -> impl Iterator<Item = usize> {
        let in_height = move |(_, y, _): &&(i64, i64, usize)| (low.y..=high.y).contains(y);
        self.columns(low, high)
            .iter()
            .filter(in_height)
            .map(|(_, _, i)| *i)
    }

    /// Those at one place with `p`
    pub fn at(&self, p: Pt) -> impl Iterator<Item = usize> {
        let (low, high) = (p.x - SAME_PLACE_NM, p.x + SAME_PLACE_NM);
        self.within(
            Pt::new(low, p.y - SAME_PLACE_NM),
            Pt::new(high, p.y + SAME_PLACE_NM),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layer::kicad;

    fn layer(row: usize) -> Layer {
        kicad::layer(["F.Mask", "F.Cu", "B.Cu", "B.Mask"][row])
    }

    fn look(row: usize, symbol: Symbol, at: Pt, degrees: f64) -> Look {
        Look {
            row,
            symbol: Rc::new(symbol),
            at,
            turn: Turn {
                degrees,
                is_mirrored: false,
            },
        }
    }

    fn toe(copper: Vec<Look>) -> Toe {
        Toe {
            footprint: 0,
            side: Side::Front,
            at: Pt::new(1_000_000, 2_000_000),
            number: "1".into(),
            net: None,
            mounting: Mounting::Unknown,
            bore: None,
            copper,
            mask: Vec::new(),
            paste: Vec::new(),
            open: Vec::new(),
            property: None,
        }
    }

    const SIZE: Pt = Pt {
        x: 800_000,
        y: 400_000,
    };

    #[test]
    fn a_pad_with_its_mask() {
        let at = Pt::new(1_000_000, 2_000_000);
        let mut pin = toe(vec![look(1, Symbol::Rect(SIZE), at, 90.0)]);
        let larger = Pt::new(500_000, 900_000);
        // The opening is drawn the other way round, and is 50 µm wider on each side
        pin.mask = vec![look(0, Symbol::Rect(larger), at, 0.0)];
        let pad = pin.pad(&layer);
        assert_eq!((pad.kind.as_str(), pad.shape.as_str()), ("smd", "rect"));
        assert_eq!((pad.size, pad.rotation), (SIZE, 90.0));
        assert_eq!(pad.solder_mask_margin, Some(50_000));
        assert_eq!(pad.solder_paste_margin, None);
        let names: Vec<&str> = pad.layers.iter().map(|l| &*l.name).collect();
        assert_eq!(names, ["F.Mask", "F.Cu"]);
        assert_eq!(pad.details, PadDetails::default());
    }

    #[test]
    fn a_slot_in_a_pad_off_its_middle() {
        let at = Pt::new(1_000_000, 2_300_000);
        let mut pin = toe(vec![
            look(1, Symbol::Oval(SIZE), at, 90.0),
            look(2, Symbol::Oval(SIZE), at, 90.0),
        ]);
        // The slot stands upright, as the pad does once it is turned
        pin.bore = Some(Bore {
            size: Pt::new(300_000, 600_000),
            degrees: 0.0,
            is_plated: true,
        });
        let pad = pin.pad(&layer);
        assert_eq!(pad.kind, "thru_hole");
        assert_eq!(pad.drill, Some(Pt::new(600_000, 300_000)));
        let offset = pad.details.drill_offset.unwrap();
        assert_eq!(rotate(offset, pad.rotation), Pt::new(0, 300_000));
        assert_eq!(pad.details.padstack, None);
        pin.copper[1].symbol = Rc::new(Symbol::Round(500_000));
        assert!(pin.pad(&layer).details.padstack.is_some());
    }

    /// An L whose corner is away from the pin: the anchor has to be inside the copper
    #[test]
    fn a_shape_around_its_pin() {
        let corners = [(5, 5), (50, 5), (50, 15), (15, 15), (15, 60), (5, 60)]
            .map(|(x, y)| Pt::new(x * 10_000, y * 10_000));
        let piece = Piece {
            geom: Geom::Poly(corners.to_vec()),
            width: 0,
        };
        let at = Pt::new(1_000_000, 2_000_000);
        let drawn = look(1, Symbol::Drawn(vec![piece.clone()]), at, 0.0);
        let pad = toe(vec![drawn]).pad(&layer);
        assert_eq!(pad.shape, "custom");
        let middle = pad.details.drill_offset.unwrap();
        let radius = pad.size.x / 2;
        assert!(radius > 20_000 && piece.depth_of(middle) >= radius as f64);
        let Geom::Poly(placed) = &pad.primitives[0].geom else {
            panic!("a polygon");
        };
        assert_eq!(placed[0], Pt::new(50_000 - middle.x, 50_000 - middle.y));
    }

    #[test]
    fn two_shapes_on_a_layer_are_one_pad() {
        let at = Pt::new(1_000_000, 2_000_000);
        let beside = Pt::new(1_500_000, 2_000_000);
        let pad = toe(vec![
            look(1, Symbol::Rect(SIZE), at, 0.0),
            look(1, Symbol::Round(300_000), beside, 0.0),
        ])
        .pad(&layer);
        assert_eq!((pad.shape.as_str(), pad.primitives.len()), ("custom", 2));
        assert_eq!(pad.details.padstack, None);
    }

    #[test]
    fn a_pin_without_copper() {
        let mut pin = toe(Vec::new());
        pin.bore = Some(Bore {
            size: Pt::new(3_200_000, 3_200_000),
            degrees: 0.0,
            is_plated: false,
        });
        let pad = pin.pad(&layer);
        assert_eq!(pad.kind, "np_thru_hole");
        assert_eq!((pad.size.x, pad.layers.len()), (3_200_000, 0));
    }

    #[test]
    fn places_by_point_and_box() {
        let points = [(0, 0), (1_000, 500), (50_000, 0), (0, 90_000)];
        let places = Places::of(points.into_iter().map(|(x, y)| Pt::new(x, y)));
        let near: Vec<usize> = places.at(Pt::new(10, 10)).collect();
        assert_eq!(near, [0, 1]);
        let boxed = places.within(Pt::new(-1, 0), Pt::new(50_000, 90_000));
        assert_eq!(boxed.count(), 4);
    }
}
