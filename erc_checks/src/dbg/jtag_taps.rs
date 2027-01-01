//! The JTAG ports of a board's parts and the lines between them

use super::debug_pins::{DebugLine, DebugPort};
use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The largest resistor that still counts as part of a line and not as a pull, Ω
const SERIES_MAX: f64 = 1e3;

/// The JTAG port of a part, with one pin for each line
pub(super) struct Tap {
    pub part: PartId,
    pub fitted: bool,
    pub clock: Line,
    pub mode: Line,
    pub tdi: Line,
    pub tdo: Line,
    /// nTRST, where the part has one
    pub reset: Vec<PinId>,
}

/// What a JTAG pin is wired to, over series parts and buffers
pub(super) struct Line {
    pub pin: PinId,
    /// The pin's net and those joined with it; empty for an open pin
    pub nets: BTreeSet<NetId>,
    /// The line is a supply or a ground
    pub power: bool,
    /// The pins of ICs, connectors, test points and unfitted JTAG parts on the line, without `pin`
    pub others: BTreeSet<PinId>,
    /// A switch, a mux, a transistor, a diode or an IC without a JTAG pin there is on the line: where the signal
    /// goes is not known
    pub unsure: bool,
}

impl Line {
    fn of(cx: &Ctx, pin: PinId, jtag_pins: &BTreeSet<PinId>) -> Line {
        let b = cx.board();
        let mut line = Line {
            pin,
            nets: BTreeSet::new(),
            power: false,
            others: BTreeSet::new(),
            unsure: false,
        };
        let Some(start) = b.pin(pin).net else {
            return line;
        };
        line.nets.insert(start);
        if cx.power().is_power_net(start) {
            line.power = true;
            return line;
        }
        let mut todo = vec![start];
        while let Some(net) = todo.pop() {
            for edge in cx.conduction().edges_at(net) {
                let far = edge.far(net);
                if cx.power().is_power_net(far) {
                    continue;
                }
                match joins(edge) {
                    Some(true) if line.nets.insert(far) => todo.push(far),
                    Some(_) => {}
                    None => line.unsure = true,
                }
            }
        }
        for other in line.nets.iter().flat_map(|net| net_pins(b, *net)) {
            let part = b.pin(other).part;
            let class = cx.classes().get(part);
            if other == pin || is_passive(class) {
                continue;
            }
            let access =
                class.is_connector() || matches!(class, PartClass::TestPoint | PartClass::Mated);
            // The pads of an unfitted header still take a probe
            if access || jtag_pins.contains(&other) {
                line.others.insert(other);
            } else if cx.fitted(part) {
                line.others.insert(other);
                line.unsure |= !passes_through(cx, part, &line.nets);
            }
        }
        line
    }

    /// Whether two pins are on one line that is no supply
    pub(super) fn same(&self, other: &Line) -> bool {
        !self.power && !self.nets.is_empty() && self.nets == other.nets
    }

    /// Whether nothing but resistors, capacitors and the like is on the line
    pub(super) fn is_open(&self) -> bool {
        self.others.is_empty() && !self.unsure
    }

    /// The fitted connectors on the line
    pub(super) fn connectors(&self, cx: &Ctx) -> BTreeSet<PartId> {
        self.others
            .iter()
            .map(|pin| cx.board().pin(*pin).part)
            .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_connector())
            .collect()
    }
}

/// Whether an edge makes one line of its two nets; `None` where that depends on a control signal or a direction
fn joins(edge: &Edge) -> Option<bool> {
    match edge.element {
        Element::Resistor(ohms) => Some(ohms.is_some_and(|ohms| ohms <= SERIES_MAX)),
        Element::Inductor
        | Element::Ferrite
        | Element::Short
        | Element::Fuse
        | Element::Buffered
        | Element::Isolated => Some(true),
        Element::Capacitor(_) | Element::Coupled | Element::Clamp | Element::Inner => Some(false),
        Element::Diode
        | Element::Zener
        | Element::BodyDiode
        | Element::Transistor { .. }
        | Element::Switch
        | Element::PassGate => None,
    }
}

/// Whether a buffer or translator has a channel with both ends on the line, so that its pins there are only the way through
fn passes_through(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    nets.iter().any(|net| {
        cx.conduction()
            .edges_at(*net)
            .any(|edge| edge.part == part && nets.contains(&edge.far(*net)))
    })
}

/// Parts that neither drive a line nor take a signal from it
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_dc_tie()
        || class.is_fuse()
        || class.is_switch()
        || class.is_mechanical()
        || matches!(class, PartClass::Inductor)
}

/// The parts of the board that have a whole JTAG port, fitted or not. A part that speaks SWD too is one only where a
/// connector carries its whole JTAG port, or where its TDI or TDO is linked with another part's and both are on one
/// TCK: its pins are GPIOs otherwise.
pub(super) fn taps(cx: &Ctx) -> Vec<Tap> {
    let ports: Vec<(PartId, DebugPort)> = cx
        .components()
        .filter(|part| cx.classes().get(*part).is_ic())
        .filter_map(|part| Some((part, DebugPort::of(cx, part)?)))
        .collect();
    let jtag_pins: BTreeSet<PinId> = ports
        .iter()
        .flat_map(|(_, port)| port.pins.iter().map(|(pin, _)| *pin))
        .collect();
    let mut sure = Vec::new();
    let mut swd = Vec::new();
    for (part, port) in &ports {
        let one = |wanted: DebugLine| -> Option<Line> {
            let mut pins = port.of_line(wanted);
            let pin = pins.next()?;
            pins.next()
                .is_none()
                .then(|| Line::of(cx, pin, &jtag_pins))
        };
        let (Some(clock), Some(mode), Some(tdi), Some(tdo)) = (
            one(DebugLine::Clock),
            one(DebugLine::Data),
            one(DebugLine::Tdi),
            one(DebugLine::Tdo),
        ) else {
            continue;
        };
        let tap = Tap {
            part: *part,
            fitted: cx.fitted(*part),
            clock,
            mode,
            tdi,
            tdo,
            reset: port.of_line(DebugLine::Trst).collect(),
        };
        if port.swd && port.jtag_connectors(cx).is_empty() {
            swd.push(tap);
        } else {
            sure.push(tap);
        }
    }
    let chained = |tap: &Tap| {
        sure.iter().any(|other| {
            other.clock.same(&tap.clock) && (other.tdo.same(&tap.tdi) || other.tdi.same(&tap.tdo))
        })
    };
    let linked: Vec<bool> = swd.iter().map(chained).collect();
    let linked = swd.into_iter().zip(linked).filter(|(_, linked)| *linked);
    sure.extend(linked.map(|(tap, _)| tap));
    sure.sort_by_key(|tap| tap.part);
    sure
}

/// The groups of JTAG ports, as indices into `taps`, that share TCK and TMS, each with at least one fitted part
pub(super) fn groups(taps: &[Tap]) -> Vec<Vec<usize>> {
    let mut by_lines: BTreeMap<(Option<NetId>, Option<NetId>), Vec<usize>> = BTreeMap::new();
    for (i, tap) in taps.iter().enumerate() {
        let judged = |line: &Line| !line.power && !line.nets.is_empty();
        if judged(&tap.clock) && judged(&tap.mode) {
            let key = (
                tap.clock.nets.first().copied(),
                tap.mode.nets.first().copied(),
            );
            by_lines.entry(key).or_default().push(i);
        }
    }
    by_lines
        .into_values()
        .filter(|group| group.iter().any(|i| taps[*i].fitted))
        .collect()
}
