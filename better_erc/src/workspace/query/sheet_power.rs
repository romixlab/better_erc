//! The nets with power on a sheet, and which way charge goes through their wires.
//!
//! The direction is that of the power tree in the chosen state, no simulation: from the pin that brings a net its power
//! to the pins that take it. Where a net comes onto the sheet by a label, a power symbol or a sheet pin, that is where
//! its power comes from. A wire between two sources, or in a loop, has no direction.

mod paths;

use super::sheet_items::Place;
use super::sheets::sheets_of_pin;
use super::{On, Selected, Selection};
use crate::workspace::ItemRef;
use erc_analysis::graph::{net_pins, net_pins_with_mated, part_on_net};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::{Feed, Level, PowerWays};
use erc_analysis::scene::{Scene, Tie};
use erc_model::geometry::{Segment, SheetGeometry};
use erc_model::{Board, BoardId, LabelKind, NetId, PartClass, PartId, PinId, Pt, SheetId, Subject};
pub use paths::Run;
use paths::{End, Origin};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The nets with power on one sheet, in the chosen state
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetPower {
    /// Those that are off, the grounds and the signals are left out
    pub wires: Vec<PoweredWires>,
}

/// Wires and pins of a sheet that are joined, on a net with power
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoweredWires {
    /// The net with all its members, as a wire of [`SheetDrawing::items`](super::SheetDrawing::items) has it
    pub net: Arc<[ItemRef]>,
    /// Whether the net is on; `false` where berc cannot tell
    pub is_on: bool,
    /// The wires, and the lines of the pins on them
    pub lines: Vec<Segment>,
    /// The pieces that charge moves along; empty where no way from a source to a load is known
    pub runs: Vec<Run>,
}

impl Selection {
    /// The nets with power on a sheet. `None` for an item that is no sheet of a selected board, and for a sheet without
    /// a drawing.
    pub fn sheet_power(&self, sheet: &ItemRef) -> Option<SheetPower> {
        let (selected, Subject::Sheet(board, id)) = self.find(sheet)? else {
            return None;
        };
        let drawing = selected.sheet_drawn((board, id))?;
        Some(selected.sheet_power((board, id), drawing.geometry()))
    }
}

impl Selected {
    fn sheet_power(&self, (board, id): (BoardId, SheetId), g: &SheetGeometry) -> SheetPower {
        // A board that is taken off has no power
        let Some(on) = self.circuit(board) else {
            return SheetPower::default();
        };
        let place = Place::new(self, (board, id), g);
        let scene = Scene::of(place.design_board(), g);
        let states = &on.circuit.analyses.power_states;
        let ways = states.ways(&on.levels.power);
        let mut taken: BTreeMap<NetId, Taken> = BTreeMap::new();
        let wires = scene.ties.iter().filter_map(|tie| {
            let own = place.net_id(tie)?;
            let net = on.circuit.net(board, own)?;
            let level = on.level(net).filter(|level| *level != Level::Off)?;
            if on.circuit.analyses.power.is_ground(net) {
                return None;
            }
            let runs = match level {
                Level::On => {
                    let taken = taken
                        .entry(net)
                        .or_insert_with(|| Taken::of(&on, &ways, net, board));
                    OnSheet {
                        place: &place,
                        g,
                        sheet: id,
                        taken,
                    }
                    .runs(tie)
                }
                Level::Off | Level::Unknown => Vec::new(),
            };
            Some(PoweredWires {
                net: place.members(own),
                is_on: level == Level::On,
                lines: lines(g, tie),
                runs,
            })
        });
        SheetPower {
            wires: wires.collect(),
        }
    }
}

/// The wires of a tie and the lines of its pins; a power symbol's pin has none to show
fn lines(g: &SheetGeometry, tie: &Tie) -> Vec<Segment> {
    let wires = tie.wires.iter().map(|w| g.wires[*w].segment());
    let pins = tie.pins.iter().filter_map(|p| {
        let symbol = &g.symbols[p.symbol];
        let pin = &symbol.pins[p.pin];
        (!symbol.power).then(|| Segment::new(pin.at, pin.root()))
    });
    wires.chain(pins).filter(|l| !l.is_empty()).collect()
}

/// Where a net has its power from and where it is taken, by the pins of one board. For the other boards the contacts of
/// the connector stand.
struct Taken {
    /// Each with its part
    sources: BTreeMap<PinId, PartId>,
    sinks: BTreeSet<PinId>,
}

impl Taken {
    fn of(on: &On, ways: &PowerWays, net: NetId, board: BoardId) -> Taken {
        let circuit = on.circuit;
        let b = circuit.on();
        let origins = ways.origins(net);
        let brought = origins.sources.iter();
        let mut sources: BTreeSet<PinId> = brought.flat_map(|s| pins_on(b, s.part, net)).collect();
        sources.extend(origins.feeds.iter().flat_map(|f| on.brings(f, net)));
        let loads = circuit.analyses.power_tree.loads.get(&net);
        let mut sinks: BTreeSet<PinId> = loads.into_iter().flatten().copied().collect();
        let onward = ways.onward(net);
        sinks.extend(onward.iter().flat_map(|f| on.takes(f, net)));
        sinks.retain(|pin| !sources.contains(pin));

        let here = |pin: PinId| match circuit.origin(Subject::Pin(circuit.board, pin)) {
            Subject::Pin(of, pin) if of == board => Some(pin),
            _ => None,
        };
        let part = |pin: PinId| (pin, circuit_board(on, board).pin(pin).part);
        let is_away = |pin: &PinId| here(*pin).is_none();
        let contacts = net_pins_with_mated(b, net).filter(|p| b.mated.contains(p));
        let contacts: Vec<PinId> = contacts.filter_map(here).collect();
        let mut out = Taken {
            sources: sources.iter().copied().filter_map(here).map(part).collect(),
            sinks: sinks.iter().copied().filter_map(here).collect(),
        };
        if sources.iter().any(is_away) {
            out.sources.extend(contacts.iter().copied().map(part));
        }
        if sinks.iter().any(is_away) {
            out.sinks.extend(contacts);
        }
        out
    }
}

/// A board of the snapshot's design, with the ids of its sheets
fn circuit_board<'s>(on: &On<'s>, board: BoardId) -> &'s Board {
    on.selected.snapshot.design.board(board)
}

/// The pins of a part on a net
fn pins_on(b: &Board, part: PartId, net: NetId) -> impl Iterator<Item = PinId> + '_ {
    let pins = b.part(part).pins.iter().copied();
    pins.filter(move |p| b.pin(*p).net == Some(net))
}

impl On<'_> {
    /// The pins that a feed brings power to a net with: behind its inductor or diode for a switching converter
    fn brings(&self, feed: &Feed, net: NetId) -> Vec<PinId> {
        let through = self.at_switch_node(feed.part, net);
        if !through.is_empty() {
            return through;
        }
        let pins = self.power_pins(feed, net);
        let what = &self.circuit.analyses.pins;
        let is_output = |p: &PinId| what.what(*p) == Some(PinUse::PowerOutput);
        let outputs: Vec<PinId> = pins.iter().copied().filter(is_output).collect();
        if outputs.is_empty() { pins } else { outputs }
    }

    /// The pins that a feed takes power from a net with
    fn takes(&self, feed: &Feed, net: NetId) -> Vec<PinId> {
        let mut pins = self.power_pins(feed, net);
        pins.extend(self.at_switch_node(feed.part, net));
        pins
    }

    /// The pins of a feed's part on a net but for those that only sense or control
    fn power_pins(&self, feed: &Feed, net: NetId) -> Vec<PinId> {
        let what = &self.circuit.analyses.pins;
        let is_other = |pin: PinId| {
            let what = what.what(pin);
            let is_signal =
                |w: PinUse| w.is_enable() || matches!(w, PinUse::Feedback | PinUse::Sense);
            feed.enable == Some(pin) || what.is_some_and(is_signal)
        };
        let pins = pins_on(self.circuit.on(), feed.part, net);
        pins.filter(|pin| !is_other(*pin)).collect()
    }

    /// The pins on a net of the inductors and diodes between it and the switch node of a converter
    fn at_switch_node(&self, converter: PartId, net: NetId) -> Vec<PinId> {
        let (b, analyses) = (self.circuit.on(), &self.circuit.analyses);
        let nodes = analyses.power_tree.of_part(converter);
        let nodes: BTreeSet<NetId> = nodes
            .filter_map(|c| c.switch_node)
            .filter(|node| *node != net)
            .collect();
        let view = self.circuit.view();
        let is_between = |pin: &PinId| {
            let part = b.pin(*pin).part;
            let class = analyses.classes.get(part);
            matches!(class, PartClass::Inductor | PartClass::Diode { .. })
                && view.fitted(part)
                && nodes.iter().any(|node| part_on_net(b, part, *node))
        };
        net_pins(b, net).filter(is_between).collect()
    }
}

/// The rest of a net, as a label, a power symbol or a sheet pin joins it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beyond {
    /// By its name, on every sheet
    Anywhere,
    /// By its name on this sheet
    Sheet,
    /// In the sheets above this one
    Above,
    /// In the sheet of a sheet symbol and those in it; `None` where the design does not know the sheet
    Inside(Option<SheetId>),
}

/// One sheet with a net on it
struct OnSheet<'a> {
    place: &'a Place<'a>,
    g: &'a SheetGeometry,
    sheet: SheetId,
    taken: &'a Taken,
}

impl OnSheet<'_> {
    /// The pieces of joined wires that charge moves along
    fn runs(&self, tie: &Tie) -> Vec<Run> {
        if self.taken.sources.is_empty() {
            return Vec::new();
        }
        let wires: Vec<Segment> = tie
            .wires
            .iter()
            .map(|w| self.g.wires[*w].segment())
            .collect();
        let mut ends = self.pins(tie);
        ends.extend(self.joints(tie));
        paths::runs(&wires, &self.g.junctions, &ends)
    }

    /// The pins of the tie's parts
    fn pins(&self, tie: &Tie) -> Vec<End> {
        let pins = tie.pins.iter().filter(|p| !self.g.symbols[p.symbol].power);
        let ends = pins.map(|p| {
            let drawn = &self.g.symbols[p.symbol].pins[p.pin];
            let pins = self.place.pins(*p);
            let source = pins.iter().find_map(|p| self.taken.sources.get(p));
            let root = drawn.root();
            End {
                at: drawn.at,
                root: (root != drawn.at).then_some(root),
                source: source.map(|part| Origin::Part(*part)),
                is_sink: pins.iter().any(|p| self.taken.sinks.contains(p)),
            }
        });
        ends.collect()
    }

    /// The labels, power symbols and sheet pins of the tie: where the net goes on, and to which part of it
    fn beyond(&self, tie: &Tie) -> Vec<(Pt, Beyond)> {
        let labels = tie.labels.iter().filter_map(|l| {
            let label = &self.g.labels[*l];
            let beyond = match label.kind {
                LabelKind::Local | LabelKind::LocalPower => Beyond::Sheet,
                LabelKind::Global | LabelKind::Power => Beyond::Anywhere,
                LabelKind::Hierarchical => Beyond::Above,
                LabelKind::SheetPin | LabelKind::Directive => return None,
            };
            Some((label.at, beyond))
        });
        let symbols = tie.pins.iter().filter_map(|p| {
            let symbol = &self.g.symbols[p.symbol];
            symbol
                .power
                .then(|| (symbol.pins[p.pin].at, Beyond::Anywhere))
        });
        let sheet_pins = tie.sheet_pins.iter().map(|p| {
            let symbol = &self.g.sheets[p.sheet];
            let child = self.place.child(symbol);
            (symbol.pins[p.pin].at, Beyond::Inside(child))
        });
        labels.chain(symbols).chain(sheet_pins).collect()
    }

    /// Where the net goes on beyond the tie, and whether power comes in there or goes out.
    ///
    /// Without a source among the tie's own pins the power must come from beyond: from the side the source is known to
    /// be on, a sheet or the sheets above, else from every name.
    fn joints(&self, tie: &Tie) -> Vec<End> {
        let own: BTreeSet<PinId> = tie.pins.iter().flat_map(|p| self.place.pins(*p)).collect();
        let has_source = own.iter().any(|p| self.taken.sources.contains_key(p));
        let sources = self.away(self.taken.sources.keys(), &own);
        let sinks = self.away(self.taken.sinks.iter(), &own);
        let beyond = self.beyond(tie);
        let is_in = |pins: &[BTreeSet<SheetId>], beyond: Beyond| {
            pins.iter()
                .any(|sheets| sheets.iter().any(|s| self.reaches(beyond, *s)))
        };
        let is_told = |b: Beyond| b != Beyond::Anywhere && is_in(&sources, b);
        let is_any_told = beyond.iter().any(|(_, b)| is_told(*b));
        let is_any_known = beyond.iter().any(|(_, b)| is_in(&sources, *b));
        let ends = beyond.iter().map(|(at, b)| {
            let comes_in = match (has_source, is_any_told) {
                (true, _) => is_in(&sources, *b),
                (false, true) => is_told(*b),
                (false, false) => is_in(&sources, *b) || !is_any_known,
            };
            let goes_out = is_in(&sinks, *b);
            End {
                at: *at,
                root: None,
                source: comes_in.then_some(Origin::Beyond),
                is_sink: goes_out && (has_source || !comes_in),
            }
        });
        ends.collect()
    }

    /// The sheets of each of `pins` that is not among `own`. A part with one of them among `own` is there with all of
    /// them, and a hidden pin shows no way.
    fn away<'p>(
        &self,
        pins: impl Iterator<Item = &'p PinId> + Clone,
        own: &BTreeSet<PinId>,
    ) -> Vec<BTreeSet<SheetId>> {
        let b = self.place.design_board();
        let here = pins.clone().filter(|p| own.contains(p));
        let here: BTreeSet<PartId> = here.map(|p| b.pin(*p).part).collect();
        let pins = pins.filter(|p| !b.pin(**p).hidden && !here.contains(&b.pin(**p).part));
        pins.map(|p| sheets_of_pin(b, *p)).collect()
    }

    /// Whether a sheet is where `beyond` leads to
    fn reaches(&self, beyond: Beyond, sheet: SheetId) -> bool {
        match beyond {
            Beyond::Anywhere => true,
            Beyond::Sheet => sheet == self.sheet,
            Beyond::Above => !self.is_inside(sheet, self.sheet),
            Beyond::Inside(child) => child.is_some_and(|child| self.is_inside(sheet, child)),
        }
    }

    /// Whether a sheet is `of` or in it, at any depth
    fn is_inside(&self, sheet: SheetId, of: SheetId) -> bool {
        let b = self.place.design_board();
        let mut above = std::iter::successors(Some(sheet), |s| b.sheet(*s).parent);
        above.any(|s| s == of)
    }
}
