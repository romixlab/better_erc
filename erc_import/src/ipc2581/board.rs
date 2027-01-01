//! The layout of an IPC-2581 file from what its layers have on them. The file draws each layer on its own, so a pad
//! is the flashes at one place on copper, mask and paste with the hole there; what has a pin is a pad of its part, what
//! has a hole and no pin is a via.

use super::features::{Features, Flash, Hole, Lettering, Plating};
use super::grid::Grid;
use super::layers::{Layers, Treatment};
use super::pads::{self, Bore, Shaped};
use super::parts::{self, Parts};
use super::plane::P;
use super::ring;
use super::shape::{Piece, extent};
use crate::notes::Notes;
use erc_model::footprint::deg360;
use erc_model::layout::{
    BoardData, BoardText, Depth, Footprint, FootprintAttrs, FootprintId, Geom, Layer, LayerKind,
    LayerRole, LayerSet, Layout, Pad, PadDetails, PadId, Pt, Shape, Side, Stated, Track, Via,
    ViaCover, Zone, ZoneFill,
};
use erc_model::{Fact, Field, NoteKind, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Two things closer than this are at one place, nm
const SAME_PLACE_NM: f64 = 10_000.0;

/// The name of a zone that stands for a teardrop, as KiCad begins it
const TEARDROP: &str = "$teardrop";

/// A place in whole nanometres, to sort and compare by
type Spot = (i64, i64);

fn spot(p: P) -> Spot {
    (p.x.round() as i64, p.y.round() as i64)
}

/// What makes flashes of several layers one pad
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key<'d> {
    /// The number of a `PadStack`
    Stack(usize),
    Place {
        part: Option<&'d str>,
        pin: Option<&'d str>,
        is_via: bool,
        at: Spot,
    },
}

/// The flashes of one pad or via, by index
struct Cluster<'d> {
    flashes: Vec<usize>,
    at: P,
    part: Option<usize>,
    pin: Option<&'d str>,
    /// What the pin is called beside its number
    title: Option<&'d str>,
    is_via: bool,
    hole: Option<usize>,
    /// It went into a via
    is_used: bool,
}

/// What the file has, and what is still to be made of it
pub(super) struct Source<'a, 'd> {
    pub layers: &'a Layers<'d>,
    pub features: &'a Features<'d>,
    pub parts: &'a Parts<'d>,
    /// The edge of the board and its cutouts
    pub profile: Vec<Piece>,
    pub file: &'a str,
    pub provenance: &'a Provenance,
    pub is_kicad: bool,
}

/// The widest line along the edge of poured copper that changes nothing, nm: what an arc loses as straight edges
const EDGE_NM_MAX: f64 = 2_000.0;

/// What did not fit together, so that the layout does not state it
#[derive(Default)]
struct Gaps {
    vias: bool,
    holes: bool,
    fills: bool,
}

struct Builder<'a, 'd> {
    src: Source<'a, 'd>,
    notes: &'a mut Notes,
    clusters: Vec<Cluster<'d>>,
    /// The clusters with copper, by where it is
    copper: Grid,
    /// The clusters at each place, those without copper too
    spots: BTreeMap<Spot, Vec<usize>>,
    /// The openings in the mask of each side: the front first
    openings: [Openings; 2],
    layout: Layout,
    gaps: Gaps,
}

/// The openings in the solder mask of a side
#[derive(Default)]
struct Openings {
    pieces: Vec<Piece>,
    grid: Grid,
}

impl Openings {
    fn add(&mut self, piece: Piece) {
        if let Some(extent) = extent(std::slice::from_ref(&piece)) {
            self.grid.add(self.pieces.len(), extent);
            self.pieces.push(piece);
        }
    }

    fn holds(&self, at: P) -> bool {
        self.grid.at(at).iter().any(|i| self.pieces[*i].holds(at))
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Front => 0,
        Side::Back => 1,
    }
}

/// The layout of a board, with its parts, pads, copper and holes
pub(super) fn layout<'a, 'd>(src: Source<'a, 'd>, notes: &'a mut Notes) -> Layout {
    let layout = Layout {
        file: src.file.to_owned(),
        thickness: src.layers.thickness,
        layers: src.layers.table(),
        stackup: src.layers.stackup.clone(),
        ..Layout::default()
    };
    let mut b = Builder {
        src,
        notes,
        clusters: Vec::new(),
        copper: Grid::default(),
        spots: BTreeMap::new(),
        openings: Default::default(),
        layout,
        gaps: Gaps::default(),
    };
    b.footprints();
    b.cluster();
    b.find_openings();
    b.match_pins();
    b.bore();
    b.pads();
    b.drawings();
    b.areas();
    b.texts();
    b.edge();
    b.net_names();
    b.layout.states = b.states();
    b.layout
}

impl<'a, 'd> Builder<'a, 'd> {
    fn layer(&self, index: usize) -> &'a Layer {
        &self.src.layers.all[index].layer
    }

    fn flash(&self, index: usize) -> &'a Flash<'d> {
        &self.src.features.flashes[index]
    }

    /// The flash of a cluster on a layer of this role
    fn on(&self, cluster: usize, role: LayerRole) -> Option<&'a Flash<'d>> {
        let flashes = self.clusters[cluster].flashes.iter();
        flashes
            .map(|i| self.flash(*i))
            .find(|f| self.layer(f.layer).role == role)
    }

    /// The copper layers a cluster is on
    fn depths(&self, cluster: usize) -> BTreeSet<Depth> {
        let flashes = self.clusters[cluster].flashes.iter();
        flashes
            .filter_map(|i| self.layer(self.flash(*i).layer).role.depth())
            .collect()
    }

    /// Whether a piece of the copper of a cluster is as asked
    fn has_copper(&self, cluster: usize, is: impl Fn(&Piece) -> bool) -> bool {
        self.clusters[cluster].flashes.iter().any(|i| {
            let flash = self.flash(*i);
            self.layer(flash.layer).is_copper() && flash.drawing.pieces(flash.place).iter().any(&is)
        })
    }

    /// Whether the copper of a cluster lies over a place or around it: a pad may have an opening for its drill
    fn surrounds(&self, cluster: usize, at: P) -> bool {
        self.has_copper(cluster, |p| p.surrounds(at))
    }

    fn footprints(&mut self) {
        let parts = self.src.parts;
        for part in &parts.all {
            let fact = |text: &str| Fact::new(text.to_owned(), self.src.provenance.clone());
            self.layout.footprints.push(Footprint {
                reference: part.reference.to_owned(),
                lib_id: part.library_name.unwrap_or_default().to_owned(),
                value: part.value.unwrap_or_default().to_owned(),
                rotation: part.place.part_rotation(),
                attrs: FootprintAttrs {
                    mount: match part.mount {
                        Some("SMT") => Some("smd".to_owned()),
                        Some("THMT") => Some("through_hole".to_owned()),
                        _ => None,
                    },
                    dnp: !part.is_fitted,
                    ..FootprintAttrs::default()
                },
                fields: part
                    .fields
                    .iter()
                    .map(|(name, text)| Field::new(name.clone(), fact(text)))
                    .collect(),
                ..bare(part.place.at.on_board(), part.side)
            });
        }
    }

    /// Puts the flashes together that are one pad
    fn cluster(&mut self) {
        let mut known: BTreeMap<Key<'d>, usize> = BTreeMap::new();
        for (i, flash) in self.src.features.flashes.iter().enumerate() {
            let kind = self.layer(flash.layer).kind();
            if !matches!(kind, LayerKind::Copper | LayerKind::Mask | LayerKind::Paste) {
                continue;
            }
            let Some(at) = flash.drawing.middle(flash.place) else {
                continue;
            };
            let key = match flash.group {
                Some(number) => Key::Stack(number),
                None => Key::Place {
                    part: flash.owner.part,
                    pin: flash.pin,
                    is_via: flash.is_via,
                    at: spot(flash.place.at),
                },
            };
            let cluster = *known.entry(key).or_insert(self.clusters.len());
            if cluster == self.clusters.len() {
                self.clusters.push(Cluster {
                    flashes: Vec::new(),
                    at,
                    part: flash.owner.part.and_then(|p| self.src.parts.get(p)),
                    pin: flash.pin,
                    title: flash.title,
                    is_via: flash.is_via,
                    hole: None,
                    is_used: false,
                });
            }
            self.clusters[cluster].flashes.push(i);
        }
        self.join_openings();
        for cluster in 0..self.clusters.len() {
            let place = spot(self.clusters[cluster].at);
            self.spots.entry(place).or_default().push(cluster);
            let copper: Vec<Piece> = self.clusters[cluster]
                .flashes
                .iter()
                .map(|i| self.flash(*i))
                .filter(|f| self.layer(f.layer).is_copper())
                .flat_map(|f| f.drawing.pieces(f.place))
                .collect();
            if let Some(extent) = extent(&copper) {
                self.copper.add(cluster, extent);
            }
        }
    }

    /// Joins openings without a pin to the one pad at their place: some tools name the pin on copper only
    fn join_openings(&mut self) {
        let mut pads: BTreeMap<Spot, Vec<usize>> = BTreeMap::new();
        let mut alone = Vec::new();
        for cluster in 0..self.clusters.len() {
            let c = &self.clusters[cluster];
            if !self.depths(cluster).is_empty() {
                pads.entry(spot(c.at)).or_default().push(cluster);
            } else if c.pin.is_none() {
                alone.push(cluster);
            }
        }
        for cluster in alone {
            let place = spot(self.clusters[cluster].at);
            if let Some([pad]) = pads.get(&place).map(Vec::as_slice) {
                let flashes = std::mem::take(&mut self.clusters[cluster].flashes);
                self.clusters[*pad].flashes.extend(flashes);
            }
        }
    }

    fn find_openings(&mut self) {
        let side = |layer: usize| match self.layer(layer).role {
            LayerRole::Mask(side) => Some(side_index(side)),
            _ => None,
        };
        let mut found: Vec<(usize, Piece)> = Vec::new();
        let features = self.src.features;
        for flash in &features.flashes {
            if let Some(side) = side(flash.layer) {
                let pieces = flash.drawing.pieces(flash.place);
                found.extend(pieces.into_iter().map(|p| (side, p)));
            }
        }
        for pour in &features.pours {
            if let Some(side) = side(pour.layer) {
                let piece = Piece::Area {
                    outer: pour.outer.clone(),
                    holes: pour.holes.clone(),
                    width: pour.width,
                };
                found.push((side, piece));
            }
        }
        for (side, piece) in found {
            self.openings[side].add(piece);
        }
    }

    /// Gives pads without a pin that of the package which lies on them, where the file names no pad for that pin
    fn match_pins(&mut self) {
        let parts = self.src.parts;
        let mut named: BTreeSet<(usize, &str)> = BTreeSet::new();
        for c in &self.clusters {
            if let (Some(part), Some(pin)) = (c.part, c.pin) {
                named.insert((part, pin));
            }
        }
        let holes: BTreeSet<Spot> = self.src.features.holes.iter().map(|h| spot(h.at)).collect();
        for (part, p) in parts.all.iter().enumerate() {
            let outer = LayerRole::on(LayerKind::Copper, p.side);
            for pin in parts.pins(part) {
                if named.contains(&(part, pin.number)) {
                    continue;
                }
                let at = p.place.to(pin.at);
                let free = |c: &usize| {
                    let c = &self.clusters[*c];
                    c.pin.is_none() && !c.is_via && c.part.is_none_or(|own| own == part)
                };
                let near = self.copper.at(at).into_iter().filter(free);
                let under = near.filter(|c| {
                    let is_bored = holes.contains(&spot(self.clusters[*c].at));
                    (pin.is_through && is_bored || self.on(*c, outer).is_some())
                        && self.surrounds(*c, at)
                });
                let found = under.min_by(|a, b| {
                    // A via may lie in the pad of a pin: what has a hole is the pin only for one that goes through
                    let is_other =
                        |c: usize| holes.contains(&spot(self.clusters[c].at)) != pin.is_through;
                    // A ring around a pad is not that pad
                    let is_open = |c: usize| !self.has_copper(c, |p| p.holds(at));
                    let off = |c: usize| self.clusters[c].at.distance(at);
                    let by_kind = is_other(*a).cmp(&is_other(*b));
                    by_kind
                        .then_with(|| is_open(*a).cmp(&is_open(*b)))
                        .then_with(|| off(*a).total_cmp(&off(*b)))
                });
                if let Some(found) = found {
                    let cluster = &mut self.clusters[found];
                    cluster.part = Some(part);
                    cluster.pin = Some(pin.number);
                    cluster.title = pin.name;
                }
            }
        }
        // The name of a pin whose pad the file names itself
        for c in &mut self.clusters {
            if let (Some(part), Some(number), None) = (c.part, c.pin, c.title) {
                let pin = parts.pins(part).iter().find(|p| p.number == number);
                c.title = pin.and_then(|p| p.name);
            }
        }
    }

    /// Gives each hole to the pad it is in, makes a via of it, or a hole of its own
    fn bore(&mut self) {
        let features = self.src.features;
        let held = self.pins_that_hold();
        let covers = self.covers();
        let plated = features.holes.iter().filter(|h| h.plating != Plating::None);
        let plated: BTreeSet<Spot> = plated.map(|h| spot(h.at)).collect();
        for (i, hole) in features.holes.iter().enumerate() {
            let is_again = plated.contains(&spot(hole.at));
            let is_partial = hole.span.is_some_and(|s| s != self.outer());
            if hole.plating == Plating::None && (is_again || is_partial) {
                self.second_drill(hole, is_again);
                continue;
            }
            if let Some(outline) = &hole.outline
                && hole.plating == Plating::None
            {
                self.cutout(outline);
                continue;
            }
            if let Some(cluster) = self.pad_of(hole).or_else(|| self.pad_of_none(hole)) {
                self.clusters[cluster].hole = Some(i);
                continue;
            }
            let is_round = (hole.size[0] - hole.size[1]).abs() < 1.0;
            match hole.plating {
                Plating::None => self.lone_hole(hole, &held),
                Plating::Via | Plating::Capped | Plating::Plated if is_round => {
                    self.via(hole, &covers);
                }
                _ => self.lost(hole),
            }
        }
        let clusters = self.clusters.iter();
        let bare = clusters
            .filter(|c| c.is_via && !c.is_used && c.hole.is_none())
            .count();
        if bare > 0 {
            self.gaps.vias = true;
            let text = format!("pads of vias without a hole, not read: {bare}");
            self.notes.missing(self.src.file, "LayerFeature", text);
        }
    }

    /// A hole that takes the plating out of a part of another, or one that ends inside the board
    fn second_drill(&mut self, hole: &Hole<'d>, is_again: bool) {
        let text = if is_again {
            "the board model has no second drills: a hole at the place of a plated one is not read"
        } else {
            self.gaps.holes = true;
            "a hole without plating that does not go through the board is not read"
        };
        let net = hole.owner.net.unwrap_or("Hole");
        self.notes.once(self.src.file, net, NoteKind::Ignored, text);
    }

    fn lost(&mut self, hole: &Hole<'d>) {
        self.gaps.holes = true;
        self.gaps.vias |= hole.owner.net.is_some();
        let text = "plated holes without a pad are not read";
        let net = hole.owner.net.unwrap_or("Hole");
        self.notes.once(self.src.file, net, NoteKind::Missing, text);
    }

    /// The outer copper layers of the board
    fn outer(&self) -> [Depth; 2] {
        let copper = self.src.layers.copper();
        let depth = |i: Option<&usize>| i.and_then(|i| self.layer(*i).role.depth());
        [
            depth(copper.first()).unwrap_or(Depth::TOP),
            depth(copper.last()).unwrap_or(Depth::BOTTOM),
        ]
    }

    /// The ends of a hole among the copper layers
    fn ends(&self, hole: &Hole<'d>) -> [Depth; 2] {
        hole.span.unwrap_or_else(|| self.outer())
    }

    /// A pad with a pin in a file that does not list its part, such as one for fabrication alone: it gets a footprint
    /// without a designator
    fn pad_of_none(&mut self, hole: &Hole<'d>) -> Option<usize> {
        let found = self.spots.get(&spot(hole.at))?.iter().copied().find(|c| {
            let c = &self.clusters[*c];
            c.part.is_none() && c.pin.is_some() && !c.is_via && c.hole.is_none()
        })?;
        let part = self.free(hole.at, Side::Front);
        let cluster = &mut self.clusters[found];
        cluster.part = Some(part);
        cluster.pin = None;
        Some(found)
    }

    /// The pad that a hole belongs to: one of a part, with copper at both ends of the hole
    fn pad_of(&self, hole: &Hole<'d>) -> Option<usize> {
        let ends = self.ends(hole);
        let owner = hole.owner.part.and_then(|p| self.src.parts.get(p));
        let mut near = self.copper.at(hole.at);
        near.extend(self.spots.get(&spot(hole.at)).into_iter().flatten());
        let is_here = |c: &usize| self.clusters[*c].at.distance(hole.at) <= SAME_PLACE_NM;
        let is_free = |c: &usize| {
            let c = &self.clusters[*c];
            c.hole.is_none() && !c.is_via
        };
        let is_of_part = |c: &usize| self.clusters[*c].part.is_some();
        let has_via_pad = near
            .iter()
            .any(|c| is_here(c) && !is_of_part(c) && !self.depths(*c).is_empty());
        let fits = |c: &usize| {
            let depths = self.depths(*c);
            let is_through = ends.iter().all(|e| depths.contains(e));
            let is_owner = owner.is_some() && self.clusters[*c].part == owner;
            match hole.plating {
                Plating::Via | Plating::Capped => is_through && is_here(c) && !has_via_pad,
                // A via in the pad of a part has pads of its own
                Plating::Plated if has_via_pad => is_here(c) && (is_through || is_owner),
                Plating::Plated => self.surrounds(*c, hole.at) && (is_through || is_here(c)),
                Plating::None => is_here(c) || is_through && self.surrounds(*c, hole.at),
            }
        };
        near.iter()
            .copied()
            .filter(|c| is_free(c) && is_of_part(c) && fits(c))
            .min_by(|a, b| {
                let rank = |c: usize| {
                    let c = &self.clusters[c];
                    (owner.is_some() && c.part != owner, c.at.distance(hole.at))
                };
                let (a, b) = (rank(*a), rank(*b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
    }

    /// The pins of packages that no pad was found for, by where they are
    fn pins_that_hold(&self) -> (Grid, Vec<(P, usize, &'d str)>) {
        let parts = self.src.parts;
        let used: BTreeSet<(usize, &str)> = self
            .clusters
            .iter()
            .filter_map(|c| Some((c.part?, c.pin?)))
            .collect();
        let (mut grid, mut pins) = (Grid::default(), Vec::new());
        for (part, p) in parts.all.iter().enumerate() {
            for pin in parts.pins(part) {
                if used.contains(&(part, pin.number)) {
                    continue;
                }
                let at = p.place.to(pin.at);
                let off = P::new(SAME_PLACE_NM, SAME_PLACE_NM);
                grid.add(pins.len(), [at.minus(off), at.plus(off)]);
                // The name of a pin that only holds the part is the tool's own
                pins.push((at, part, if pin.is_mechanical { "" } else { pin.number }));
            }
        }
        (grid, pins)
    }

    /// A hole without plating and without a pad: one of the part that has a pin there or that the file names, else
    /// one of the board
    fn lone_hole(&mut self, hole: &Hole<'d>, (grid, pins): &(Grid, Vec<(P, usize, &'d str)>)) {
        let pin = grid
            .at(hole.at)
            .into_iter()
            .map(|i| pins[i])
            .find(|(at, ..)| at.distance(hole.at) <= SAME_PLACE_NM);
        let owner = hole.owner.part.and_then(|p| self.src.parts.get(p));
        let part = pin.map(|(_, part, _)| part).or(owner);
        let number = pin.map_or("", |(.., number)| number);
        let bore = bore(hole);
        let footprint = part.unwrap_or_else(|| self.free(bore.at, Side::Front));
        let is_round = (hole.size[0] - hole.size[1]).abs() < 1.0;
        let layers = self.src.layers.all.iter();
        let layers = layers.filter(|l| match l.layer.role {
            LayerRole::Copper(_) => true,
            LayerRole::Mask(side) => self.openings[side_index(side)].holds(hole.at),
            _ => false,
        });
        let pad = Pad {
            kind: "np_thru_hole".to_owned(),
            shape: if is_round { "circle" } else { "oval" }.to_owned(),
            number: parts::pad_number(number, self.src.is_kicad).to_owned(),
            at: bore.at.on_board(),
            rotation: deg360(bore.angle),
            size: pads::whole(bore.size),
            drill: Some(pads::whole(bore.size)),
            layers: layers.map(|l| l.layer.clone().into()).collect(),
            ..bare_pad(footprint)
        };
        self.add(pad);
    }

    /// Adds a pad, and names it in its footprint
    fn add(&mut self, pad: Pad) {
        let id = PadId::from_index(self.layout.pads.len());
        self.layout.footprints[pad.footprint.index()].pads.push(id);
        self.layout.pads.push(pad);
    }

    /// A footprint for what belongs to no part, by index
    fn free(&mut self, at: P, side: Side) -> usize {
        let mut footprint = bare(at.on_board(), side);
        footprint.attrs.board_only = true;
        self.layout.footprints.push(footprint);
        self.layout.footprints.len() - 1
    }

    /// The places that the layers of fillings, plugs and covers name, by what they do
    fn covers(&self) -> Vec<(Treatment, BTreeSet<Spot>)> {
        let layers = self.src.layers.all.iter().enumerate();
        layers
            .filter_map(|(i, l)| {
                let flashes = self.src.features.flashes.iter();
                let places = flashes.filter(|f| f.layer == i).map(|f| spot(f.place.at));
                Some((l.treatment?, places.collect()))
            })
            .collect()
    }

    fn via(&mut self, hole: &Hole<'d>, covers: &[(Treatment, BTreeSet<Spot>)]) {
        let ends = self.ends(hole);
        let near = self.copper.at(hole.at).into_iter().filter(|c| {
            let c = &self.clusters[*c];
            c.part.is_none() && c.at.distance(hole.at) <= SAME_PLACE_NM
        });
        let mut pads: Vec<usize> = near.collect();
        // Where the file says which pads are those of vias, the others are not
        if pads.iter().any(|c| self.clusters[*c].is_via) {
            pads.retain(|c| self.clusters[*c].is_via);
        }
        let flashes: Vec<&Flash<'d>> = pads
            .iter()
            .flat_map(|c| &self.clusters[*c].flashes)
            .map(|i| self.flash(*i))
            .filter(|f| {
                let depth = self.layer(f.layer).role.depth();
                depth.is_some_and(|d| (ends[0]..=ends[1]).contains(&d))
            })
            .collect();
        let widths = flashes
            .iter()
            .filter_map(|f| pads::size_along(f, 0.0))
            .map(|[w, h]| w.min(h));
        let Some(size) = widths.reduce(f64::min) else {
            self.lost(hole);
            return;
        };
        let net = flashes.iter().find_map(|f| f.owner.net).or(hole.owner.net);
        let layer = |depth: Depth| {
            let role = LayerRole::Copper(depth);
            let found = self.src.layers.of(role).next();
            found.map(|i| self.layer(i).clone())
        };
        let layers: Vec<Layer> = ends.iter().filter_map(|d| layer(*d)).collect();
        let outer = self.outer();
        // Which of the blind ones are made by laser the file does not say
        let kind = match (ends[0] == outer[0], ends[1] == outer[1]) {
            (true, true) => "through",
            (false, false) => "buried",
            _ => "blind",
        };
        let via = Via {
            at: hole.at.on_board(),
            size: size.round() as i64,
            drill: hole.size[0].round() as i64,
            layers,
            kind: kind.to_owned(),
            net_name: net.map(str::to_owned),
            cover: self.cover(hole, ends, covers),
        };
        self.layout.vias.push(via);
        for cluster in pads {
            self.clusters[cluster].is_used = true;
        }
    }

    /// How a via is closed: covered where the mask has no opening over it, and what the layers for that say. Those
    /// layers name only the vias they close, so none of them says that a via is open.
    fn cover(
        &self,
        hole: &Hole<'d>,
        ends: [Depth; 2],
        covers: &[(Treatment, BTreeSet<Spot>)],
    ) -> ViaCover {
        let named = |t: Treatment| {
            covers
                .iter()
                .any(|(own, places)| *own == t && places.contains(&spot(hole.at)))
        };
        let tented = |side: Side| {
            let reaches = ends.iter().any(|d| d.side() == Some(side));
            if named(Treatment::Covered(side)) {
                return Some(true);
            }
            let is_told = self.tells(LayerKind::Mask, side);
            (reaches && is_told).then(|| !self.openings[side_index(side)].holds(hole.at))
        };
        let yes = |is: bool| is.then_some(true);
        ViaCover {
            tented_front: tented(Side::Front),
            tented_back: tented(Side::Back),
            plugged: yes(named(Treatment::Plugged)),
            filled: yes(named(Treatment::Filled)),
            capped: yes(named(Treatment::Capped) || hole.plating == Plating::Capped),
        }
    }

    /// The pads of the parts, and the flashes that belong to none
    fn pads(&mut self) {
        for cluster in 0..self.clusters.len() {
            let c = &self.clusters[cluster];
            if c.is_used || c.flashes.is_empty() {
                continue;
            }
            match c.part {
                Some(part) => self.pad(cluster, part),
                None if c.is_via => {}
                None => self.loose(cluster),
            }
        }
    }

    fn pad(&mut self, cluster: usize, part: usize) {
        let features = self.src.features;
        let side = self.layout.footprints[part].side;
        let copper = [side, side.other()].map(|s| LayerRole::on(LayerKind::Copper, s));
        let hole = self.clusters[cluster].hole.map(|i| &features.holes[i]);
        let main = copper
            .iter()
            .find_map(|role| self.on(cluster, *role))
            .unwrap_or_else(|| self.flash(self.clusters[cluster].flashes[0]));
        let layer = self.layer(main.layer);
        let Some(shaped) = pads::shaped(main, hole.map(bore), layer) else {
            let text = "pads without an area are not read";
            let reference = &self.layout.footprints[part].reference;
            self.notes.ignored(self.src.file, reference, text);
            return;
        };
        let (mask, paste) = self.openings_of(cluster, main, shaped.rotation);
        let roles: BTreeSet<LayerRole> = self.clusters[cluster]
            .flashes
            .iter()
            .map(|i| self.layer(self.flash(*i).layer).role)
            .collect();
        // Plating joins the layers between the pads, whether they have a ring there or not
        let plated = hole.filter(|h| h.plating != Plating::None);
        let joined = plated.map(|h| self.ends(h));
        let has = |l: &Layer| {
            let is_joined = joined.zip(l.role.depth());
            roles.contains(&l.role) || is_joined.is_some_and(|([a, b], d)| (a..=b).contains(&d))
        };
        let layers = self.src.layers.all.iter().map(|l| &l.layer);
        let layers: Vec<LayerSet> = layers
            .filter(|l| has(l))
            .map(|l| l.clone().into())
            .collect();
        let c = &self.clusters[cluster];
        let net = c.flashes.iter().find_map(|i| self.flash(*i).owner.net);
        let Shaped {
            shape,
            at,
            size,
            rotation,
            details,
            primitives,
        } = shaped;
        let pad = Pad {
            number: parts::pad_number(c.pin.unwrap_or_default(), self.src.is_kicad).to_owned(),
            kind: match hole.map(|h| h.plating) {
                None => "smd",
                Some(Plating::None) => "np_thru_hole",
                Some(_) => "thru_hole",
            }
            .to_owned(),
            shape: shape.to_owned(),
            at,
            rotation,
            size,
            drill: hole.map(|h| bore(h).drill(rotation)),
            layers,
            net_name: net.or(hole.and_then(|h| h.owner.net)).map(str::to_owned),
            pin_function: c.title.map(str::to_owned),
            solder_mask_margin: mask,
            solder_paste_margin: paste.map(|(margin, _)| margin),
            solder_paste_ratio: paste.map(|(_, ratio)| ratio).filter(|r| *r != 0.0),
            primitives,
            details,
            ..bare_pad(part)
        };
        self.add(pad);
    }

    /// How much larger the openings of a pad in the mask and in the stencil are than its copper
    fn openings_of(
        &mut self,
        cluster: usize,
        main: &Flash<'d>,
        rotation: f64,
    ) -> (Option<i64>, Option<(i64, f64)>) {
        if !self.layer(main.layer).is_copper() {
            return (None, None);
        }
        let find = |kind: LayerKind| {
            Side::BOTH
                .iter()
                .find_map(|s| self.on(cluster, LayerRole::on(kind, *s)))
        };
        let (mask, paste) = (find(LayerKind::Mask), find(LayerKind::Paste));
        let mask = mask.and_then(|f| pads::margin(main, f, rotation));
        if mask.is_some_and(|(_, is_even)| !is_even) {
            let text = "a mask opening that is not the same all around its pad has the lesser of its margins";
            let pin = main.pin.unwrap_or("Pad");
            self.notes.ignored(self.src.file, pin, text);
        }
        let paste = paste.and_then(|f| pads::paste(main, f, rotation));
        (mask.map(|(margin, _)| margin), paste)
    }

    /// Flashes that belong to no part and have no hole: copper with a net counts as poured, the rest is drawn
    fn loose(&mut self, cluster: usize) {
        let flashes = self.clusters[cluster].flashes.clone();
        for i in flashes {
            let flash = self.flash(i);
            let layer = self.layer(flash.layer);
            for piece in flash.drawing.pieces(flash.place) {
                match (piece, flash.owner.net) {
                    (
                        Piece::Area {
                            outer,
                            holes,
                            width,
                        },
                        Some(net),
                    ) if layer.is_copper() => {
                        self.widened(width, Some(net));
                        if let Some(corners) = ring::join(&outer, &holes) {
                            self.zone(corners, layer, Some(net), None);
                        }
                    }
                    (piece, _) => self.layout.graphics.extend(pads::shape(&piece, layer)),
                }
            }
        }
    }

    /// Notes a line along the edge of poured copper: the fill of a zone has no width of its own, so how far the copper
    /// reaches is then not stated
    fn widened(&mut self, width: f64, net: Option<&str>) {
        if width > EDGE_NM_MAX {
            self.gaps.fills = true;
            let text = "the line around a filled area makes its copper larger and is not read";
            let net = net.unwrap_or("Contour");
            self.notes.once(self.src.file, net, NoteKind::Ignored, text);
        }
    }

    fn zone(&mut self, corners: Vec<Pt>, layer: &Layer, net: Option<&str>, name: Option<&str>) {
        let fill = ZoneFill::new(layer.clone(), &corners);
        self.layout.zones.push(Zone {
            name: name.map(str::to_owned),
            net_name: net.map(str::to_owned),
            layers: vec![layer.clone().into()],
            outline: corners,
            priority: 0,
            connect_pads: String::new(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: Vec::new(),
            filled: true,
            fills: fill.into_iter().collect(),
        });
    }

    /// Where what belongs to a part is drawn: with the part, else on the board
    fn canvas(&mut self, part: Option<&str>) -> &mut Vec<Shape> {
        match part.and_then(|p| self.src.parts.get(p)) {
            Some(part) => &mut self.layout.footprints[part].graphics,
            None => &mut self.layout.graphics,
        }
    }

    /// Whether the outline comes from the board's profile, so its layer says the same again
    fn is_profiled(&self, layer: &Layer) -> bool {
        layer.role == LayerRole::Outline && !self.src.profile.is_empty()
    }

    fn drawings(&mut self) {
        let features = self.src.features;
        for stroke in &features.strokes {
            let layer = self.layer(stroke.layer);
            let owner = stroke.owner;
            let is_track = layer.is_copper()
                && !stroke.is_graphic
                && (owner.net.is_some() || owner.part.is_none());
            if is_track {
                self.track(&stroke.piece, layer, owner.net);
            } else if !self.is_profiled(layer) {
                let shape = pads::shape(&stroke.piece, layer);
                self.canvas(owner.part).extend(shape);
            }
        }
    }

    fn track(&mut self, piece: &Piece, layer: &Layer, net: Option<&str>) {
        let mut add = |start: P, mid: Option<P>, end: P, width: f64| {
            let width = width.round() as i64;
            let (from, to) = (start.on_board(), end.on_board());
            if width > 0 && (from != to || mid.is_some()) {
                self.layout.tracks.push(Track {
                    layer: layer.clone(),
                    start: from,
                    mid: mid.map(P::on_board),
                    end: to,
                    width,
                    net_name: net.map(str::to_owned),
                });
            }
        };
        match piece {
            Piece::Line {
                ends: [a, b],
                width,
            } => add(*a, None, *b, *width),
            Piece::Arc {
                through: [a, b, c],
                width,
            } => add(*a, Some(*b), *c, *width),
            Piece::Ring {
                center,
                radius,
                width,
            } => {
                for [a, b, c] in pads::halves(*center, *radius) {
                    add(a, Some(b), c, *width);
                }
            }
            Piece::Area { .. } => {}
        }
    }

    fn areas(&mut self) {
        let features = self.src.features;
        for pour in &features.pours {
            let layer = self.layer(pour.layer);
            if self.is_profiled(layer) {
                continue;
            }
            let Some(corners) = ring::join(&pour.outer, &pour.holes) else {
                continue;
            };
            if layer.is_copper() && !pour.is_graphic {
                self.widened(pour.width, pour.owner.net);
                let name = pour.is_teardrop.then_some(TEARDROP);
                self.zone(corners, layer, pour.owner.net, name);
                continue;
            }
            let shape = Shape {
                layer: layer.clone(),
                geom: Geom::Poly(corners),
                width: pour.width.round() as i64,
                filled: true,
            };
            self.canvas(pour.owner.part).push(shape);
        }
    }

    fn texts(&mut self) {
        let features = self.src.features;
        for lettering in &features.letterings {
            let layer = self.layer(lettering.layer);
            let [low, high] = lettering.extent;
            let text = BoardText {
                layer: layer.clone(),
                text: lettering.text.clone(),
                at: P::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0).on_board(),
                size: letter_height(lettering),
                hidden: false,
                // The file does not say which way it reads: as it should on its side
                mirrored: layer.side() == Some(Side::Back),
                // Its strokes are drawings of their own, each with its width
                stroke: None,
            };
            match lettering.part.and_then(|p| self.src.parts.get(p)) {
                Some(part) => self.layout.footprints[part].texts.push(text),
                None => self.layout.texts.push(text),
            }
        }
    }

    /// The layer of the board's edge, by the name the file gives it where it has one
    fn edge_layer(&self) -> Layer {
        let named = self.src.layers.of(LayerRole::Outline).next();
        named.map_or_else(
            || Layer::new("Profile", LayerRole::Outline),
            |i| self.layer(i).clone(),
        )
    }

    fn edge(&mut self) {
        let layer = self.edge_layer();
        let shapes = self
            .src
            .profile
            .iter()
            .filter_map(|p| pads::shape(p, &layer));
        self.layout.graphics.extend(shapes);
    }

    /// A cutout that the file mills as a hole
    fn cutout(&mut self, outline: &[P]) {
        let layer = self.edge_layer();
        let corners = ring::on_board(outline);
        let next = corners.iter().cycle().skip(1);
        let edges = corners.iter().zip(next).map(|(a, b)| Shape {
            layer: layer.clone(),
            geom: Geom::Line(*a, *b),
            width: 0,
            filled: false,
        });
        self.layout.graphics.extend(edges);
    }

    fn net_names(&mut self) {
        let layout = &self.layout;
        let pads = layout.pads.iter().map(|p| &p.net_name);
        let tracks = layout.tracks.iter().map(|t| &t.net_name);
        let vias = layout.vias.iter().map(|v| &v.net_name);
        let zones = layout.zones.iter().map(|z| &z.net_name);
        let all = pads.chain(tracks).chain(vias).chain(zones);
        let names: BTreeSet<&String> = all.flatten().collect();
        self.layout.net_names = names.into_iter().cloned().collect();
    }

    /// Whether the file says what is on the layer of this kind on a side. KiCad lists the layers it exports and leaves
    /// out the features of an empty one.
    fn tells(&self, kind: LayerKind, side: Side) -> bool {
        let mut layers = self.src.layers.of(LayerRole::on(kind, side));
        layers.any(|l| {
            let features = self.src.features;
            (self.src.is_kicad || features.told.contains(&l)) && !features.carved.contains(&l)
        })
    }

    /// Whether the layer is in the file, drawn or known to be empty
    fn is_told(&self, layer: usize) -> bool {
        self.src.is_kicad || self.src.features.told.contains(&layer)
    }

    /// Whether the file gives the tracks and vias of every copper layer, and whether their fills too
    fn tells_copper(&self) -> [bool; 2] {
        let copper = self.src.layers.copper();
        let has_copper =
            !copper.is_empty() && copper.iter().all(|l| self.is_told(*l)) && !self.gaps.vias;
        let is_carved = copper.iter().any(|l| self.src.features.carved.contains(l));
        // A teardrop is no pour: with nothing else the zones may be without their fills
        let is_poured = self
            .src
            .features
            .pours
            .iter()
            .any(|p| self.layer(p.layer).is_copper() && !p.is_graphic && !p.is_teardrop);
        [
            has_copper,
            has_copper && is_poured && !is_carved && !self.gaps.fills,
        ]
    }

    /// Whether the openings for the paste are in the file. A stencil is made only for a side with parts to solder.
    fn tells_paste(&self) -> bool {
        let told = Side::BOTH.map(|s| self.tells(LayerKind::Paste, s));
        let needs = |side: Side| {
            let mut pads = self.layout.pads.iter();
            pads.any(|p| p.kind == "smd" && p.on_side(LayerKind::Copper, side))
        };
        told.contains(&true)
            && Side::BOTH
                .iter()
                .zip(told)
                .all(|(side, is)| is || !needs(*side))
    }

    /// Whether a drawing comes with the words of its texts. Without them it is lines only, and a check of the texts
    /// would find none.
    fn tells_texts(&self, kind: LayerKind) -> bool {
        let mut texts = self.src.features.letterings.iter();
        texts.any(|t| self.layer(t.layer).kind() == kind)
    }

    /// Whether the silkscreen is in the file, on each side that has parts
    fn tells_silk(&self) -> bool {
        let is_used = |side: Side| self.layout.footprints.iter().any(|f| f.side == side);
        let has = |side: Side| self.tells(LayerKind::Silk, side);
        Side::BOTH.iter().any(|s| has(*s)) && Side::BOTH.iter().all(|s| has(*s) || !is_used(*s))
    }

    /// Whether the file says which part the silkscreen belongs to. Where all its shapes are the board's own, the tool
    /// may have left the parts out.
    fn tells_part_silk(&self) -> bool {
        let is_silk = |s: &Shape| s.layer.kind() == LayerKind::Silk;
        let mut parts = self.layout.footprints.iter();
        self.tells_silk()
            && (parts.any(|f| f.graphics.iter().any(is_silk))
                || !self.layout.graphics.iter().any(is_silk))
    }

    fn tells_holes(&self) -> bool {
        let (layers, features) = (self.src.layers, self.src.features);
        let is_drilled = (0..layers.all.len()).any(|l| layers.is_drilled(l) && self.is_told(l));
        (is_drilled || !features.holes.is_empty()) && !features.lost_slots && !self.gaps.holes
    }

    /// What the file states of the board
    fn states(&self) -> Stated {
        let layout = &self.layout;
        let [has_copper, has_fills] = self.tells_copper();
        let drawn = layout.footprints.iter().flat_map(|f| &f.graphics);
        let mut drawn = drawn.map(|s| s.layer.kind());
        let is_filled = |v: &Via| v.cover.filled.is_some() || v.cover.capped.is_some();
        let has_filled = !layout.vias.is_empty() && layout.vias.iter().all(is_filled);
        let has_pads = layout.pads.iter().any(|p| !p.number.is_empty());
        let has_mask = Side::BOTH.iter().all(|s| self.tells(LayerKind::Mask, *s));
        let stated = [
            (BoardData::Positions, !self.src.parts.all.is_empty()),
            (BoardData::Pads, has_pads),
            (BoardData::Nets, !layout.net_names.is_empty()),
            (BoardData::Copper, has_copper),
            (BoardData::Fills, has_fills),
            (BoardData::Mask, has_mask),
            (BoardData::Paste, self.tells_paste()),
            (BoardData::Silk, self.tells_silk()),
            (BoardData::Texts, self.tells_texts(LayerKind::Silk)),
            (BoardData::PartSilk, self.tells_part_silk()),
            (BoardData::Fab, self.tells_texts(LayerKind::Fab)),
            (
                BoardData::Courtyard,
                drawn.any(|k| k == LayerKind::Courtyard),
            ),
            (BoardData::Outline, layout.outline().next().is_some()),
            (BoardData::Stackup, self.src.layers.has_sheets()),
            (BoardData::Drills, self.tells_holes()),
            (BoardData::ViaFill, has_filled),
        ];
        let stated = stated.iter().filter(|(_, is)| *is);
        stated.map(|(data, _)| *data).collect()
    }
}

/// Letters and digits much narrower than they are high
const NARROW: &str = "1IJfijlrt";

/// Whether a letter or digit is as high as its font
fn is_tall(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || "bdfhkl".contains(c)
}

/// The height of the letters of a text, which the file gives by the box around them alone: the short side of the box,
/// the long one for a single letter. Zero, which is not known, for a text of low letters or signs, for one of a few
/// narrow letters, whose box may be higher than wide, and for several lines.
fn letter_height(lettering: &Lettering<'_>) -> i64 {
    let [low, high] = lettering.extent;
    let (w, h) = (high.x - low.x, high.y - low.y);
    let text = lettering.text.trim();
    let letters = || text.chars().filter(char::is_ascii_alphanumeric);
    let is_wide = letters().any(|c| !NARROW.contains(c));
    let height = match (text.chars().count(), letters().count()) {
        _ if text.lines().count() != 1 || !letters().any(is_tall) => 0.0,
        (1, _) => w.max(h),
        (_, 2..) if is_wide => w.min(h),
        _ => 0.0,
    };
    height.round() as i64
}

fn bore(hole: &Hole<'_>) -> Bore {
    Bore {
        at: hole.at,
        size: hole.size,
        angle: hole.angle,
    }
}

/// A footprint with nothing on it
fn bare(at: Pt, side: Side) -> Footprint {
    Footprint {
        reference: String::new(),
        part: None,
        schematic_path: None,
        lib_id: String::new(),
        value: String::new(),
        side,
        at,
        rotation: 0.0,
        attrs: FootprintAttrs::default(),
        fields: Vec::new(),
        pads: Vec::new(),
        graphics: Vec::new(),
        texts: Vec::new(),
        net_tie_pad_groups: Vec::new(),
        models: Vec::new(),
        settings: Default::default(),
        zones: Vec::new(),
    }
}

/// A pad of a footprint with nothing stated
fn bare_pad(footprint: usize) -> Pad {
    Pad {
        footprint: FootprintId::from_index(footprint),
        number: String::new(),
        kind: String::new(),
        shape: String::new(),
        at: Pt::default(),
        rotation: 0.0,
        size: Pt::default(),
        drill: None,
        layers: Vec::new(),
        net_name: None,
        net: None,
        property: None,
        pin_function: None,
        pin_type: None,
        solder_mask_margin: None,
        solder_paste_margin: None,
        solder_paste_ratio: None,
        zone_connect: None,
        primitives: Vec::new(),
        details: PadDetails::default(),
    }
}
