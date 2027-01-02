//! Everything that a board's layers have on them, as the file draws it: pads, lines, areas, holes and letters. What
//! each is for the board is decided later, in [`super::board`].

use super::ReadError;
use super::layers::Layers;
use super::plane::{P, Place, length};
use super::ring;
use super::shape::{Drawing, Form, Piece, Shapes, Size, extent, spine};
use super::xml::Node;
use crate::notes::Notes;
use erc_model::NoteKind;
use erc_model::layout::{Depth, LayerKind};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Who something belongs to
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Owner<'d> {
    pub net: Option<&'d str>,
    pub part: Option<&'d str>,
}

/// A pad on one layer
pub(super) struct Flash<'d> {
    pub layer: usize,
    pub place: Place,
    pub drawing: Rc<Drawing>,
    pub owner: Owner<'d>,
    pub pin: Option<&'d str>,
    /// What the pin is called beside its number
    pub title: Option<&'d str>,
    pub is_via: bool,
    /// The pads and the hole of one `PadStack` have one number
    pub group: Option<usize>,
}

/// A line, an arc or a circle on one layer
pub(super) struct Stroke<'d> {
    pub layer: usize,
    pub piece: Piece,
    pub owner: Owner<'d>,
    /// Drawn, and not part of a connection
    pub is_graphic: bool,
}

/// A filled area on one layer
pub(super) struct Pour<'d> {
    pub layer: usize,
    pub outer: Vec<P>,
    pub holes: Vec<Vec<P>>,
    /// Of the line along its edges, which makes it larger
    pub width: f64,
    pub owner: Owner<'d>,
    pub is_teardrop: bool,
    pub is_graphic: bool,
}

/// What is in a hole
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plating {
    Via,
    /// A via that is plated over
    Capped,
    Plated,
    None,
}

/// A hole, round or long
pub(super) struct Hole<'d> {
    pub at: P,
    pub size: Size,
    /// How far a long one is turned, degrees
    pub angle: f64,
    pub plating: Plating,
    /// The copper layers it joins; `None` for all of them
    pub span: Option<[Depth; 2]>,
    pub owner: Owner<'d>,
    /// The outline of a cutout, which is neither round nor long with round or square ends
    pub outline: Option<Vec<P>>,
}

/// A text, by the box around its letters
pub(super) struct Lettering<'d> {
    pub layer: usize,
    pub text: String,
    pub extent: [P; 2],
    pub part: Option<&'d str>,
}

/// Everything on the layers of a board
#[derive(Default)]
pub(super) struct Features<'d> {
    pub flashes: Vec<Flash<'d>>,
    pub strokes: Vec<Stroke<'d>>,
    pub pours: Vec<Pour<'d>>,
    pub holes: Vec<Hole<'d>>,
    pub letterings: Vec<Lettering<'d>>,
    /// The layers that the file draws
    pub told: BTreeSet<usize>,
    /// The layers on which something is taken away and not drawn, so what is left of them is not known
    pub carved: BTreeSet<usize>,
    /// Whether a long hole is left out because the file does not say where it is, or what it looks like
    pub lost_slots: bool,
}

/// The names that the file uses for something: some tools put the name of the board before each
pub(super) struct Names<'d> {
    prefix: String,
    /// The nets that the file lists; empty where it lists none
    nets: BTreeSet<&'d str>,
}

impl<'d> Names<'d> {
    pub fn read(step: Node<'d>) -> Names<'d> {
        let logical = step.all("LogicalNet");
        let physical = step.all("PhyNetGroup").flat_map(|g| g.all("PhyNet"));
        let mut names = Names {
            prefix: format!("{}:", step.attr("name").unwrap_or_default()),
            nets: BTreeSet::new(),
        };
        names.nets = logical
            .chain(physical)
            .filter_map(|n| n.attr("name"))
            .collect();
        names
    }

    pub fn clean(&self, name: &'d str) -> &'d str {
        name.strip_prefix(&self.prefix)
            .filter(|n| !n.is_empty())
            .unwrap_or(name)
    }

    /// A net by its name; `None` for a name that the list of nets lacks: a tool names the net of a pin without a
    /// connection so
    pub fn net(&self, name: &'d str) -> Option<&'d str> {
        let is_net = self.nets.is_empty() || self.nets.contains(name);
        is_net.then(|| self.clean(name))
    }
}

/// What reading the features needs
pub(super) struct Reader<'a, 'd> {
    pub shapes: &'a Shapes<'d>,
    pub layers: &'a Layers<'d>,
    pub names: &'a Names<'d>,
    pub unit: f64,
    pub file: &'a str,
}

/// What a whole `Set` has in common
#[derive(Clone, Copy, Default)]
struct Group<'d> {
    layer: usize,
    owner: Owner<'d>,
    /// The name of a padstack
    stack: Option<&'d str>,
    /// The number of a `PadStack`
    number: Option<usize>,
    span: Option<[Depth; 2]>,
    is_via: bool,
    is_graphic: bool,
    is_teardrop: bool,
}

const FIDUCIALS: [&str; 5] = [
    "Fiducial",
    "GlobalFiducial",
    "LocalFiducial",
    "BadBoardMark",
    "GoodPanelMark",
];

impl<'d> Reader<'_, 'd> {
    /// The features of a board
    pub fn read(&self, step: Node<'d>, notes: &mut Notes) -> Result<Features<'d>, ReadError> {
        let mut out = Features::default();
        let stacks = pads_of_stacks(step);
        for feature in step.all("LayerFeature") {
            let name = feature.attr("layerRef").unwrap_or_default();
            let Some(layer) = self.layers.find(name) else {
                let text = "the features of a layer that the list of layers lacks are not read";
                notes.missing(self.file, name, text);
                continue;
            };
            out.told.insert(layer);
            let group = Group {
                layer,
                span: self.layers.span(self.layers.all[layer].node.child("Span")),
                ..Group::default()
            };
            for set in feature.all("Set") {
                self.set(set, group, &stacks, &mut out, notes)?;
            }
        }
        self.pad_stacks(step, &mut out)?;
        for shape in self.shapes.unread() {
            let text = format!("shapes of this kind are not read: {shape}");
            notes.ignored(self.file, "LayerFeature", text);
        }
        Ok(out)
    }

    /// Whether what a set draws is taken away from its layer
    fn is_negative(&self, set: Node<'d>, layer: usize) -> bool {
        let layer = &self.layers.all[layer];
        let own = set
            .attr("polarity")
            .is_some_and(|p| p.eq_ignore_ascii_case("NEGATIVE"));
        // Openings in the mask are drawn on a layer of either kind
        if layer.layer.is_copper() {
            own || layer.is_negative
        } else {
            own && !layer.is_negative
        }
    }

    fn set(
        &self,
        set: Node<'d>,
        above: Group<'d>,
        stacks: &StackPads<'d>,
        out: &mut Features<'d>,
        notes: &mut Notes,
    ) -> Result<(), ReadError> {
        if self.is_negative(set, above.layer) {
            out.carved.insert(above.layer);
            let text = "copper or an opening drawn as what is taken away is not read";
            notes.ignored(self.file, set.attr("net").unwrap_or("Set"), text);
            return Ok(());
        }
        let usage = set.attr("geometryUsage").unwrap_or_default();
        let named = |attr: &str| set.attr(attr).map(|n| self.names.clean(n));
        let text = text_of(set);
        let group = Group {
            owner: Owner {
                net: match set.attr("net") {
                    Some(net) => self.names.net(net),
                    None => above.owner.net,
                },
                part: named("componentRef").or(above.owner.part),
            },
            stack: set.attr("geometry").or(above.stack),
            is_via: above.is_via || set.attr("padUsage") == Some("VIA"),
            is_graphic: above.is_graphic || matches!(usage, "GRAPHIC" | "TEXT"),
            is_teardrop: above.is_teardrop || usage == "TEARDROP",
            ..above
        };
        let mut letters: Vec<Piece> = Vec::new();
        for node in set.children() {
            match node.name() {
                "Pad" => self.pad(node, group, stacks, out)?,
                name if FIDUCIALS.contains(&name) => self.pad(node, group, stacks, out)?,
                "Hole" => self.hole(node, group, out),
                "SlotCavity" | "Slot" => self.slot(node, group, out, notes)?,
                "Set" => self.set(node, group, stacks, out, notes)?,
                "Features" => {
                    let pieces = self.pieces(node, group, out)?;
                    if text.is_some() {
                        letters.extend(pieces);
                    } else {
                        draw(pieces, group, out);
                    }
                }
                _ => {}
            }
        }
        if let Some(text) = text
            && let Some(extent) = spine(&letters)
        {
            out.letterings.push(Lettering {
                layer: group.layer,
                text,
                extent,
                part: group.owner.part,
            });
        }
        Ok(())
    }

    /// What a `Features` draws, once at each of its places; a `Text` in it goes to the letterings at once
    fn pieces(
        &self,
        node: Node<'d>,
        group: Group<'d>,
        out: &mut Features<'d>,
    ) -> Result<Vec<Piece>, ReadError> {
        let turned = Place::xform(node, self.unit);
        let mut places: Vec<Place> = node
            .all("Location")
            .filter_map(|l| P::read(l, ["x", "y"], self.unit))
            .map(|at| Place::moved(at).of(turned))
            .collect();
        if places.is_empty() {
            places.push(turned);
        }
        let mut pieces = Vec::new();
        for place in places {
            if let Some(text) = node.child("Text") {
                out.letterings.extend(self.text(text, place, group));
            } else if let Some(drawing) = self.shapes.of(node, self.unit)? {
                pieces.extend(drawing.pieces(place));
            }
        }
        Ok(pieces)
    }

    /// A text that the file gives by its letters and the box around them
    fn text(&self, node: Node<'d>, place: Place, group: Group<'d>) -> Option<Lettering<'d>> {
        let text = node.attr("textString")?.to_owned();
        let bounds = node.child("BoundingBox")?;
        let low = P::read(bounds, ["lowerLeftX", "lowerLeftY"], self.unit)?;
        let high = P::read(bounds, ["upperRightX", "upperRightY"], self.unit)?;
        let place = place.of(Place::xform(node, self.unit));
        let (a, b) = (place.to(low), place.to(high));
        Some(Lettering {
            layer: group.layer,
            text,
            extent: [
                P::new(a.x.min(b.x), a.y.min(b.y)),
                P::new(a.x.max(b.x), a.y.max(b.y)),
            ],
            part: group.owner.part,
        })
    }

    fn pad(
        &self,
        node: Node<'d>,
        group: Group<'d>,
        stacks: &StackPads<'d>,
        out: &mut Features<'d>,
    ) -> Result<(), ReadError> {
        let stack = node.attr("padstackDefRef").or(group.stack);
        let mut place = Place::read(node, self.unit);
        let mut drawing = self.shapes.of(node, self.unit)?;
        if drawing.is_none()
            && let Some(stack) = stack
            && let Some(layer) = self.layers.all[group.layer].node.attr("name")
            && let Some(pad) = stacks.get(&(stack, layer))
        {
            drawing = self.shapes.of(*pad, self.unit)?;
            place = place.of(Place::read(*pad, self.unit));
        }
        let Some(drawing) = drawing else {
            return Ok(());
        };
        let pin = node.child("PinRef");
        let part = pin.and_then(|p| p.attr("componentRef"));
        out.flashes.push(Flash {
            layer: group.layer,
            place,
            drawing,
            owner: Owner {
                part: part.map(|p| self.names.clean(p)).or(group.owner.part),
                ..group.owner
            },
            pin: pin.and_then(|p| p.attr("pin")),
            title: pin.and_then(|p| p.attr("title")),
            // Some tools put the pads of a whole net in one set with its vias
            is_via: group.is_via && pin.is_none(),
            group: group.number,
        });
        Ok(())
    }

    fn hole(&self, node: Node<'d>, group: Group<'d>, out: &mut Features<'d>) {
        let at = P::read(node, ["x", "y"], self.unit);
        let diameter = length(node, "diameter", self.unit).filter(|d| *d > 0.0);
        let (Some(at), Some(diameter)) = (at, diameter) else {
            return;
        };
        out.holes.push(Hole {
            at: at.plus(Place::xform(node, self.unit).at),
            size: [diameter; 2],
            angle: 0.0,
            plating: plating(node),
            span: self.layers.span(node.child("Span")).or(group.span),
            owner: group.owner,
            outline: None,
        });
    }

    fn slot(
        &self,
        node: Node<'d>,
        group: Group<'d>,
        out: &mut Features<'d>,
        notes: &mut Notes,
    ) -> Result<(), ReadError> {
        let name = node.attr("name").unwrap_or("SlotCavity");
        let Some(drawing) = self.shapes.of(node, self.unit)? else {
            out.lost_slots = true;
            notes.invalid(self.file, name, "a slot without a shape is not read");
            return Ok(());
        };
        // An outline has places of its own, a shape around its middle needs one
        if node.child("Location").is_none() && !matches!(drawing.form, Form::Drawn(_)) {
            out.lost_slots = true;
            let text = "the file does not say where a slot is";
            notes.once(self.file, name, NoteKind::Missing, text);
            return Ok(());
        }
        let place = Place::read(node, self.unit);
        let Some(slot) = Slot::of(&drawing, place) else {
            out.lost_slots = true;
            notes.invalid(self.file, name, "a slot without a size is not read");
            return Ok(());
        };
        out.holes.push(Hole {
            at: slot.at,
            size: slot.size,
            angle: slot.angle,
            plating: plating(node),
            span: self.layers.span(node.child("Span")).or(group.span),
            owner: group.owner,
            outline: slot.outline,
        });
        Ok(())
    }

    /// The pads and holes of the first revision's `PadStack`, which stand beside the layers. A tool that gives both
    /// means the same pads.
    fn pad_stacks(&self, step: Node<'d>, out: &mut Features<'d>) -> Result<(), ReadError> {
        let is_drawn =
            |kind: LayerKind, flash: &Flash<'d>| self.layers.all[flash.layer].layer.kind() == kind;
        let has_pads = out.flashes.iter().any(|f| is_drawn(LayerKind::Copper, f));
        let round = |at: P| (at.x.round() as i64, at.y.round() as i64);
        let mut holes: BTreeSet<(i64, i64)> = out.holes.iter().map(|h| round(h.at)).collect();
        for (number, stack) in step.all("PadStack").enumerate() {
            let net = stack.attr("net").and_then(|n| self.names.net(n));
            let group = Group {
                owner: Owner { net, part: None },
                number: Some(number),
                ..Group::default()
            };
            let hole = stack.child("LayerHole");
            let hole_at = hole.and_then(|h| P::read(h, ["x", "y"], self.unit));
            if let (Some(hole), Some(at)) = (hole, hole_at)
                && holes.insert(round(at))
            {
                self.hole(hole, group, out);
            }
            if has_pads {
                continue;
            }
            for pad in stack.all("LayerPad") {
                let layer = pad.attr("layerRef").and_then(|n| self.layers.find(n));
                let Some(layer) = layer else {
                    continue;
                };
                if self.layers.all[layer].is_negative && self.layers.all[layer].layer.is_copper() {
                    continue;
                }
                out.told.insert(layer);
                let group = Group { layer, ..group };
                self.pad(pad, group, &StackPads::new(), out)?;
            }
        }
        Ok(())
    }
}

/// Puts the pieces of a drawing with the lines and the areas of their layer
fn draw<'d>(pieces: Vec<Piece>, group: Group<'d>, out: &mut Features<'d>) {
    for piece in pieces {
        match piece {
            Piece::Area {
                outer,
                holes,
                width,
            } => out.pours.push(Pour {
                layer: group.layer,
                outer,
                holes,
                width,
                owner: group.owner,
                is_teardrop: group.is_teardrop,
                is_graphic: group.is_graphic,
            }),
            piece => out.strokes.push(Stroke {
                layer: group.layer,
                piece,
                owner: group.owner,
                is_graphic: group.is_graphic,
            }),
        }
    }
}

/// The regular pad of each padstack on each layer
type StackPads<'d> = BTreeMap<(&'d str, &'d str), Node<'d>>;

fn pads_of_stacks<'d>(step: Node<'d>) -> StackPads<'d> {
    let mut out = StackPads::new();
    for stack in step.all("PadStackDef") {
        let regular = stack
            .all("PadstackPadDef")
            .filter(|p| p.attr("padUse") == Some("REGULAR"));
        for pad in regular {
            if let (Some(stack), Some(layer)) = (stack.attr("name"), pad.attr("layerRef")) {
                out.insert((stack, layer), pad);
            }
        }
    }
    out
}

/// What a set says it writes, where its lines are the letters of a text
fn text_of(set: Node<'_>) -> Option<String> {
    let value = |node: Node<'_>| node.attr("value").map(str::to_owned);
    let stated = set.all("NonstandardAttribute").find(|a| {
        a.attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case("TEXT"))
    });
    let first_revision = || {
        set.all("TextAttribute")
            .find(|a| a.attr("name") == Some("string"))
    };
    stated.or_else(first_revision).and_then(value)
}

fn plating(node: Node<'_>) -> Plating {
    match node.attr("platingStatus") {
        Some("VIA") => Plating::Via,
        Some("VIA_CAPPED") => Plating::Capped,
        Some("NONPLATED") => Plating::None,
        _ => Plating::Plated,
    }
}

/// A long hole
struct Slot {
    at: P,
    size: Size,
    angle: f64,
    outline: Option<Vec<P>>,
}

/// How much smaller the area of a slot with round ends may be than that of its outline, and the other way around
const SLOT_AREA_OFF_MAX: f64 = 0.05;

impl Slot {
    /// As its shape states it, else along the longest edge of its outline
    fn of(drawing: &Drawing, place: Place) -> Option<Slot> {
        let whole = place.of(drawing.place);
        let stated = |[w, h]: Size| Slot {
            at: whole.at,
            size: [w * whole.scale(), h * whole.scale()],
            angle: whole.angle(),
            outline: None,
        };
        let slot = match &drawing.form {
            Form::Circle(d) => stated([*d; 2]),
            Form::Rect(s) | Form::Oval(s) | Form::Round(s, _) | Form::Cham(s, ..) => stated(*s),
            Form::Drawn(_) => {
                let pieces = drawing.pieces(place);
                let outer = pieces.into_iter().find_map(|p| match p {
                    Piece::Area { outer, .. } => Some(outer),
                    _ => None,
                });
                Slot::along(outer?)?
            }
        };
        (slot.size[0] > 0.0 && slot.size[1] > 0.0).then_some(slot)
    }

    fn along(outer: Vec<P>) -> Option<Slot> {
        let next = outer.iter().cycle().skip(1);
        let edges = outer.iter().zip(next).map(|(a, b)| b.minus(*a));
        let length = |p: &P| p.x.hypot(p.y);
        let longest = edges.max_by(|a, b| length(a).total_cmp(&length(b)))?;
        let angle = longest.y.atan2(longest.x).to_degrees();
        let back = Place::turned(-angle, false);
        let turned = Piece::Area {
            outer: outer.iter().map(|p| back.along(*p)).collect(),
            holes: Vec::new(),
            width: 0.0,
        };
        let [low, high] = extent(&[turned])?;
        let middle = P::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0);
        let size = [high.x - low.x, high.y - low.y];
        let (box_area, small) = (size[0] * size[1], size[0].min(size[1]));
        let round_ends = box_area - small * small * (1.0 - std::f64::consts::FRAC_PI_4);
        let area = ring::area(&outer);
        let is_like = |other: f64| (area / other - 1.0).abs() <= SLOT_AREA_OFF_MAX;
        Some(Slot {
            at: Place::turned(angle, false).along(middle),
            size,
            angle,
            outline: (!is_like(box_area) && !is_like(round_ends)).then_some(outer),
        })
    }
}
