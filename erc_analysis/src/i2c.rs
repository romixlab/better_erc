//! The I2C bus recogniser (the first piece of NET-4), ported from `erc_core`'s `i2c.rs` onto the board model.
//!
//! - A bus is a pair of nets named alike with `SCL` and `SDA` in the same place, in any case (`/SCL1_3V3` and
//!   `/SDA1_3V3` make bus `/I2C1_3V3`), or with a clock and a data word beside `I2C` (`/I2C1_CLK` and `/I2C1_DAT`). A
//!   net joined over a link pairs by any of its names (`by_name`).
//! - Two nets that no name pairs are a bus when a part has its SCL pin on one and its SDA pin on the other
//!   (`by_pins`). Such a bus is named after both nets, `/CLOCK+/DATA`.
//! - A pair whose names or pins leave it open whether it is I2C (SMBus names, pins that serve SPI too) is no bus. A
//!   note names it with the reason.
//! - Its pull-up is a pair of resistors, one from each line, meeting on one net (the rail). Further resistors
//!   from a line to that rail are redundant pull-ups. Two resistors that a transistor each switches to one rail are a
//!   pair on that rail.
//! - The other parts on the lines are devices (ICs), connectors, test points, translators (a translator IC, bus
//!   buffer or isolator whose other side is another bus), discrete translators (a FET per line to another bus, the
//!   BSS138 pair, with the nets of their gates), ties (a resistor, 0 Ω or a few ohms, a ferrite, net tie or
//!   jumper per line, to another bus, or to an unnamed pair of nets that becomes an ad-hoc bus named
//!   `<bus>_to_<part>`), or unknown. A resistor from a line to a supply or a ground is a pull, not a tie, also when
//!   the other line's goes elsewhere (SCL to `+3V3`, SDA to an enable GPIO that reads a strap).
//! - Only fitted parts count: the buses are found on a [`View`], so a pull-up made DNP in the variant checked is
//!   no pull-up.
//! - Buses joined by ties form a direct segment (one electrical bus: one pull-up pair wanted), also when the ties
//!   cross SCL and SDA; buses joined by ties or translators form one logical bus.
//!
//! The analysis records what it finds; the I2C checks judge it.

use crate::class::{PartClass, PartClasses};
use crate::graph::{
    net_chains, net_degree, net_parts, part_nets, part_nets_except_pins, part_on_net,
    parts_connected,
};
use crate::power::{NameRole, read_name};
use erc_model::part_data::McuPins;
use erc_model::{Board, NetId, NetKind, PartId, View};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod by_name;
mod by_pins;

/// Index of a bus in [`I2cBuses::buses`]
pub type BusIdx = usize;

/// One I2C bus: a pair of SCL and SDA nets
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct I2cBus {
    /// `/I2C1_3V3` from `/SCL1_3V3`, `<bus>_to_<part>` for a bus found behind a tie, or `<SCL net>+<SDA net>` for a
    /// bus found by the pins on it
    pub name: String,
    pub scl: NetId,
    pub sda: NetId,
    pub pull_up: Option<PullUp>,
    /// Resistors from SCL or SDA to the pull-up's rail besides the pull-up pair
    pub redundant_pull_ups: BTreeSet<PartId>,
    pub nodes: Vec<Node>,
}

/// A pull-up pair
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullUp {
    pub scl: PartId,
    pub sda: PartId,
    /// The net both resistors meet on. For two resistors that each go to a transistor, the one rail that both
    /// transistors switch.
    pub rail: NetId,
}

/// A bus's net and pull-up on one line of its direct segment
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusLine {
    pub net: NetId,
    pub pull_up: Option<PartId>,
}

/// A part on a bus
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Node {
    Device(PartId),
    Connector(PartId),
    TestPoint(PartId),
    /// A translator IC (or a bus buffer, or an isolator) with another bus on its other side
    Translator {
        part: PartId,
        other_side: BusIdx,
    },
    /// A FET per line to another bus (the BSS138 pair), with the nets of their gates (pins named `G`, `GATE`)
    DiscreteTranslator {
        scl_fet: PartId,
        sda_fet: PartId,
        other_side: BusIdx,
        scl_gate: Option<NetId>,
        sda_gate: Option<NetId>,
    },
    /// A resistor (0 Ω, a few ohms), ferrite, net tie or jumper per line to another bus
    Tie {
        scl_tie: PartId,
        sda_tie: PartId,
        other_side: BusIdx,
    },
    /// A part whose role on the bus is not known
    Unknown(PartId),
}

impl Node {
    fn mentions(&self, part: PartId) -> bool {
        match *self {
            Node::DiscreteTranslator {
                scl_fet, sda_fet, ..
            } => scl_fet == part || sda_fet == part,
            Node::Tie {
                scl_tie, sda_tie, ..
            } => scl_tie == part || sda_tie == part,
            _ => false,
        }
    }
}

/// Every I2C bus of a board and how they join
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct I2cBuses {
    pub buses: Vec<I2cBus>,
    /// Buses joined by ties: one electrical bus each, in order of their first bus
    pub direct_segments: Vec<BTreeSet<BusIdx>>,
    /// Buses joined by ties or translators: one logical bus each
    pub same_bus_segments: Vec<BTreeSet<BusIdx>>,
    /// The buses whose SCL net is tied to the SDA line of their direct segment: a second controller for a cable plugged
    /// the other way round. The bus with the most parts says which line is which.
    pub crossed: BTreeSet<BusIdx>,
    /// What the recogniser could not place (DIAG-1): a part on a bus whose role is not known, and a pair of nets that
    /// may be a bus, with what leaves it open
    pub notes: Vec<String>,
}

impl I2cBuses {
    /// Finds the I2C buses of the base design of `board`
    pub fn of(board: &Board, classes: &PartClasses) -> I2cBuses {
        I2cBuses::on(board.view(None), classes)
    }

    /// Finds the I2C buses of `view`: the parts its variant fits
    pub fn on(view: View, classes: &PartClasses) -> I2cBuses {
        I2cBuses::with_mcu(view, classes, &McuPins::default())
    }

    /// Finds the I2C buses of `view` with what the vendor's data says of its MCU pins, which tells I2C from SPI where
    /// a part's pins serve both
    pub fn with_mcu(view: View, classes: &PartClasses, mcu: &McuPins) -> I2cBuses {
        Recogniser {
            board: view.board,
            view,
            classes,
            mcu,
        }
        .run()
    }

    /// The pull-up pairs of a segment's buses (a direct segment should have one)
    pub fn pull_ups(&self, segment: &BTreeSet<BusIdx>) -> Vec<(BusIdx, PullUp)> {
        segment
            .iter()
            .filter_map(|i| Some((*i, self.buses[*i].pull_up?)))
            .collect()
    }

    /// What a bus has on the SCL and the SDA line of its direct segment. For a [crossed](Self::crossed) bus the SCL line
    /// is its SDA net.
    pub fn lines(&self, bus: BusIdx) -> [BusLine; 2] {
        let own = &self.buses[bus];
        let mut lines = [
            BusLine {
                net: own.scl,
                pull_up: own.pull_up.map(|p| p.scl),
            },
            BusLine {
                net: own.sda,
                pull_up: own.pull_up.map(|p| p.sda),
            },
        ];
        if self.crossed.contains(&bus) {
            lines.reverse();
        }
        lines
    }

    /// The nets of the SCL and the SDA line of a direct segment
    pub fn segment_nets(&self, segment: &BTreeSet<BusIdx>) -> [BTreeSet<NetId>; 2] {
        [0, 1].map(|line| segment.iter().map(|i| self.lines(*i)[line].net).collect())
    }

    /// One bus for each physical bus: of the buses that net ties, jumpers and ferrites join, the one with the most
    /// parts. What is true of the wire is said once by it.
    pub fn physical(&self, classes: &PartClasses) -> Vec<BusIdx> {
        let mut joined = UnionFind::new(self.buses.len());
        for (i, bus) in self.buses.iter().enumerate() {
            for node in &bus.nodes {
                if let Node::Tie {
                    scl_tie,
                    sda_tie,
                    other_side,
                } = *node
                    && [scl_tie, sda_tie]
                        .iter()
                        .all(|p| classes.get(*p).is_dc_tie())
                {
                    joined.join(i, other_side);
                }
            }
        }
        joined
            .sets()
            .iter()
            .filter_map(|set| self.main_bus(set))
            .collect()
    }

    /// The bus with the most parts, the first of them; `None` for no bus
    fn main_bus(&self, set: &BTreeSet<BusIdx>) -> Option<BusIdx> {
        set.iter()
            .copied()
            .min_by_key(|i| (std::cmp::Reverse(self.buses[*i].nodes.len()), *i))
    }

    /// The direct segment a bus is in
    pub fn direct_segment(&self, bus: BusIdx) -> Option<&BTreeSet<BusIdx>> {
        self.direct_segments.iter().find(|s| s.contains(&bus))
    }

    /// The buses of the direct segment of `bus`'s logical bus other than its own direct segment: the segments
    /// behind translators, buffers and discrete translators
    pub fn segments_of_logical_bus(&self, bus: BusIdx) -> Vec<&BTreeSet<BusIdx>> {
        let Some(logical) = self.same_bus_segments.iter().find(|s| s.contains(&bus)) else {
            return Vec::new();
        };
        self.direct_segments
            .iter()
            .filter(|s| s.iter().all(|b| logical.contains(b)))
            .collect()
    }

    pub fn by_name(&self, name: &str) -> Option<&I2cBus> {
        self.buses.iter().find(|b| b.name == name)
    }

    /// The bus names of a segment, sorted
    pub fn segment_names(&self, segment: &BTreeSet<BusIdx>) -> BTreeSet<&str> {
        segment
            .iter()
            .map(|i| self.buses[*i].name.as_str())
            .collect()
    }
}

/// The two lines of a bus, as positions in the list of nets or pins they were found in, and the bus's name
#[derive(Debug, PartialEq)]
struct Lines {
    name: String,
    scl: usize,
    sda: usize,
}

struct Recogniser<'a> {
    board: &'a Board,
    view: View<'a>,
    classes: &'a PartClasses,
    mcu: &'a McuPins,
}

impl Recogniser<'_> {
    fn run(&self) -> I2cBuses {
        let nets: Vec<&str> = self.board.nets.iter().map(|n| n.name.as_str()).collect();
        let named = by_name::pairs(&nets);
        let mut buses = self.buses_of(named.sure);
        self.find_interconnects(&mut buses);
        // After the ties, so that the unnamed nets behind a tie keep the name of its bus
        let pinned = by_pins::pairs(self, &buses, named.unsure);
        if !pinned.sure.is_empty() {
            buses.extend(self.buses_of(pinned.sure));
            self.find_interconnects(&mut buses);
        }
        self.find_translators(&mut buses);
        let mut out = I2cBuses {
            buses,
            notes: pinned.not_judged,
            ..I2cBuses::default()
        };
        self.collect_segments(&mut out);
        for bus in &out.buses {
            for node in &bus.nodes {
                if let Node::Unknown(p) = node {
                    out.notes.push(format!(
                        "I2C bus {}: {} ({}) is on the bus in no known role",
                        bus.name,
                        self.board.part(*p).designator,
                        self.classes.get(*p).name()
                    ));
                }
            }
        }
        out
    }

    fn is_resistor(&self, p: PartId) -> bool {
        self.view.fitted(p) && self.classes.is(p, PartClass::Resistor)
    }

    /// A two-terminal part that ties a line to another: resistor, ferrite, net tie, jumper
    fn is_tie(&self, p: PartId) -> bool {
        let c = self.classes.get(p);
        self.view.fitted(p) && (c == PartClass::Resistor || c.is_dc_tie())
    }

    fn is_fet(&self, p: PartId) -> bool {
        self.view.fitted(p) && self.classes.get(p).is_transistor()
    }

    /// The fitted components on `nets`
    fn parts_on(&self, nets: &[NetId]) -> BTreeSet<PartId> {
        let mut parts = net_parts(self.board, nets);
        parts.retain(|p| self.view.fitted(*p));
        parts
    }

    /// Whether a net is a supply or a ground, by its name or a power symbol on it: never a line of a bus
    fn is_supply(&self, net: NetId) -> bool {
        let net = self.board.net(net);
        net.kind == NetKind::Power
            || matches!(
                read_name(&net.name, false).role,
                NameRole::Rail(_) | NameRole::Ground(_)
            )
    }

    /// The net of a part's pin named `G` or `GATE`
    fn gate(&self, part: PartId) -> Option<NetId> {
        self.board
            .part(part)
            .pins
            .iter()
            .map(|p| self.board.pin(*p))
            .find(|p| matches!(p.name.to_uppercase().as_str(), "G" | "GATE"))
            .and_then(|p| p.net)
    }

    fn buses_of(&self, pairs: Vec<Lines>) -> Vec<I2cBus> {
        pairs
            .into_iter()
            .map(|l| {
                let [scl, sda] = [l.scl, l.sda].map(NetId::from_index);
                self.bus(l.name, scl, sda)
            })
            .collect()
    }

    /// A bus on two nets with its pull-ups and parts
    fn bus(&self, name: String, scl: NetId, sda: NetId) -> I2cBus {
        let mut parts = self.parts_on(&[scl, sda]);
        let mut redundant_pull_ups = BTreeSet::new();
        let pull_up = self.pull_up(scl, sda);
        if let Some(pu) = pull_up {
            parts.remove(&pu.scl);
            parts.remove(&pu.sda);
            let r: &dyn Fn(PartId) -> bool = &|p| self.is_resistor(p);
            for line in [scl, sda] {
                for chain in net_chains(self.board, line, &[r], pu.rail) {
                    for (_, p) in chain {
                        if p != pu.scl && p != pu.sda {
                            parts.remove(&p);
                            redundant_pull_ups.insert(p);
                        }
                    }
                }
            }
        }
        I2cBus {
            name,
            scl,
            sda,
            pull_up,
            redundant_pull_ups,
            nodes: parts.into_iter().map(|p| self.node(p)).collect(),
        }
    }

    /// A resistor from SCL and one from SDA meeting on one net, or on one rail behind a transistor each
    fn pull_up(&self, scl: NetId, sda: NetId) -> Option<PullUp> {
        self.meeting_pull_up(scl, sda)
            .or_else(|| self.switched_pull_up(scl, sda))
    }

    /// Two resistors that a transistor each connects to the same rail: pull-ups that firmware switches line by line
    fn switched_pull_up(&self, scl: NetId, sda: NetId) -> Option<PullUp> {
        let (on_scl, on_sda) = (self.switched_pulls(scl), self.switched_pulls(sda));
        on_scl.iter().find_map(|(scl, rail)| {
            let (sda, _) = on_sda.iter().find(|(_, r)| r == rail)?;
            Some(PullUp {
                scl: *scl,
                sda: *sda,
                rail: *rail,
            })
        })
    }

    /// The resistors from `line` to a transistor that switches a rail, each with the rail
    fn switched_pulls(&self, line: NetId) -> Vec<(PartId, NetId)> {
        let mut out = Vec::new();
        for resistor in self.parts_on(&[line]) {
            if !self.is_resistor(resistor) {
                continue;
            }
            for net in part_nets(self.board, resistor) {
                if net == line || self.is_supply(net) {
                    continue;
                }
                let switches = self
                    .parts_on(&[net])
                    .into_iter()
                    .filter(|p| self.is_fet(*p));
                out.extend(
                    switches
                        .filter_map(|p| self.far_channel_end(p, net))
                        .filter(|far| self.is_rail(*far))
                        .map(|rail| (resistor, rail)),
                );
            }
        }
        out
    }

    /// The net at the other end of a single transistor's drain-source or collector-emitter path
    fn far_channel_end(&self, transistor: PartId, near: NetId) -> Option<NetId> {
        let end = |names: [&str; 4]| {
            let pins = self.board.part(transistor).pins.iter();
            let nets: BTreeSet<NetId> = pins
                .map(|p| self.board.pin(*p))
                .filter(|p| names.contains(&p.name.to_uppercase().as_str()))
                .filter_map(|p| p.net)
                .collect();
            (nets.len() == 1).then(|| nets.first().copied()).flatten()
        };
        let ends = [
            end(["D", "DRAIN", "C", "COLLECTOR"])?,
            end(["S", "SOURCE", "E", "EMITTER"])?,
        ];
        match ends {
            [a, b] if a == near => Some(b),
            [a, b] if b == near => Some(a),
            _ => None,
        }
    }

    /// A supply that is no ground
    fn is_rail(&self, net: NetId) -> bool {
        let name = read_name(&self.board.net(net).name, false);
        self.is_supply(net) && !matches!(name.role, NameRole::Ground(_))
    }

    /// A resistor from SCL and one from SDA meeting on one net
    fn meeting_pull_up(&self, scl: NetId, sda: NetId) -> Option<PullUp> {
        let r: &dyn Fn(PartId) -> bool = &|p| self.is_resistor(p);
        let chains = net_chains(self.board, scl, &[r, r], sda);
        let chain = chains.first()?;
        let (pin, sda_r) = chain[1];
        Some(PullUp {
            scl: chain[0].1,
            sda: sda_r,
            rail: self.board.pin(pin).net?,
        })
    }

    /// The role of a part on a bus from its class; translators and ties are resolved later
    fn node(&self, p: PartId) -> Node {
        match self.classes.get(p) {
            PartClass::Connector { .. } => Node::Connector(p),
            PartClass::TestPoint => Node::TestPoint(p),
            // An isolator splits the bus like a translator (resolved in `find_translators`)
            c if c.is_ic() && !c.is_translator() && c != PartClass::Isolator => Node::Device(p),
            _ => Node::Unknown(p),
        }
    }

    /// Resistors and transistors from a bus's lines to another bus (ties, discrete translators), or to an unnamed
    /// pair of nets with one more part on it, or more behind a net tie (a new bus behind it)
    fn find_interconnects(&self, buses: &mut Vec<I2cBus>) {
        let board = self.board;
        let mut changes: BTreeMap<BusIdx, Vec<Node>> = BTreeMap::new();
        let mut created: Vec<I2cBus> = Vec::new();
        let mentioned = |changes: &BTreeMap<BusIdx, Vec<Node>>, p: PartId| {
            changes.values().flatten().any(|n| n.mentions(p))
        };
        for (bi, bus) in buses.iter().enumerate() {
            for node in &bus.nodes {
                let Node::Unknown(part) = *node else {
                    continue;
                };
                if mentioned(&changes, part) {
                    continue;
                }
                let tie = self.is_tie(part);
                if !(tie || self.is_fet(part)) {
                    continue;
                }
                let nets = part_nets_except_pins(board, part, &["G", "GATE"]);
                let is_scl = nets.contains(&bus.scl);
                let (line, other_line) = if is_scl {
                    (bus.scl, bus.sda)
                } else {
                    (bus.sda, bus.scl)
                };
                let Some(&other_side) = nets.iter().find(|n| **n != line) else {
                    continue;
                };
                let same_kind = move |p: PartId| {
                    if tie { self.is_tie(p) } else { self.is_fet(p) }
                };
                let other_bus = buses
                    .iter()
                    .position(|b| b.scl == other_side || b.sda == other_side);
                if let Some(oi) = other_bus {
                    let other = &buses[oi];
                    let on_scl = other.scl == other_side;
                    let other_complement = if on_scl { other.sda } else { other.scl };
                    // A tie joins SCL to SDA as well: two controllers on one bus, one of them crossed. Transistors do
                    // not, nor does a part between the two lines of one bus.
                    let crossed = on_scl != is_scl;
                    if crossed && (!tie || oi == bi) {
                        continue;
                    }
                    let chains = net_chains(board, other_complement, &[&same_kind], other_line);
                    let Some(&(_, complement)) = chains.first().and_then(|c| c.first()) else {
                        continue;
                    };
                    let (scl_part, sda_part) = (part, complement);
                    let (scl_part, sda_part) = if is_scl {
                        (scl_part, sda_part)
                    } else {
                        (sda_part, scl_part)
                    };
                    let node = |other_side, swapped| {
                        let (scl_part, sda_part) = if swapped {
                            (sda_part, scl_part)
                        } else {
                            (scl_part, sda_part)
                        };
                        if tie {
                            Node::Tie {
                                scl_tie: scl_part,
                                sda_tie: sda_part,
                                other_side,
                            }
                        } else {
                            Node::DiscreteTranslator {
                                scl_fet: scl_part,
                                sda_fet: sda_part,
                                other_side,
                                scl_gate: self.gate(scl_part),
                                sda_gate: self.gate(sda_part),
                            }
                        }
                    };
                    changes.entry(bi).or_default().push(node(oi, false));
                    changes.entry(oi).or_default().push(node(bi, crossed));
                } else {
                    // The other side may be an IC or connector behind a 0 Ω on unnamed nets
                    let mut far_parts = self.parts_on(&[other_side]);
                    far_parts.remove(&part);
                    let mut targets = Vec::new();
                    for n in &bus.nodes {
                        let Node::Unknown(complement) = *n else {
                            continue;
                        };
                        if complement == part || !same_kind(complement) {
                            continue;
                        }
                        for far in &far_parts {
                            if parts_connected(board, complement, *far) {
                                targets.push((*far, complement));
                            }
                        }
                    }
                    // Behind a net tie or a jumper every part on both nets names the same pair; behind a resistor or
                    // a transistor only a single part tells a bus from two switched nets
                    let Some(&(target, complement)) = targets.first() else {
                        continue;
                    };
                    let same_pair = self.classes.get(part).is_dc_tie()
                        && targets.iter().all(|(_, c)| *c == complement);
                    if targets.len() > 1 && !same_pair {
                        continue;
                    }
                    let Some(&far_complement) = part_nets(board, complement)
                        .iter()
                        .find(|n| **n != other_line)
                    else {
                        continue;
                    };
                    if self.is_supply(other_side) || self.is_supply(far_complement) {
                        continue;
                    }
                    let (scl, sda) = if is_scl {
                        (other_side, far_complement)
                    } else {
                        (far_complement, other_side)
                    };
                    let name = format!("{}_to_{}", bus.name, board.part(target).designator);
                    let new_idx = buses.len() + created.len();
                    created.push(self.bus(name, scl, sda));
                    let (scl_tie, sda_tie) = if is_scl {
                        (part, complement)
                    } else {
                        (complement, part)
                    };
                    let node = |other_side| Node::Tie {
                        scl_tie,
                        sda_tie,
                        other_side,
                    };
                    changes.entry(bi).or_default().push(node(new_idx));
                    changes.entry(new_idx).or_default().push(node(bi));
                }
            }
        }
        buses.extend(created);
        for (bi, nodes) in changes {
            let bus = &mut buses[bi];
            for node in nodes {
                bus.nodes
                    .retain(|n| !matches!(n, Node::Unknown(p) if node.mentions(*p)));
                bus.nodes.push(node);
            }
        }
    }

    /// Translator ICs and isolators: the other bus whose SCL the IC also touches
    fn find_translators(&self, buses: &mut [I2cBus]) {
        let scls: Vec<NetId> = buses.iter().map(|b| b.scl).collect();
        for bus in buses.iter_mut() {
            for node in bus.nodes.iter_mut() {
                let Node::Unknown(part) = *node else {
                    continue;
                };
                let class = self.classes.get(part);
                if !(class.is_translator() || class == PartClass::Isolator) {
                    continue;
                }
                let mut nets = part_nets(self.board, part);
                nets.remove(&bus.scl);
                nets.remove(&bus.sda);
                let others: Vec<BusIdx> = (0..scls.len())
                    .filter(|i| nets.contains(&scls[*i]))
                    .collect();
                *node = match others[..] {
                    [other_side] => Node::Translator { part, other_side },
                    // A mux, or an MCU on several buses
                    _ => Node::Device(part),
                };
            }
        }
    }

    /// Direct segments (ties) and logical buses (ties and translators), as connected components
    fn collect_segments(&self, out: &mut I2cBuses) {
        let n = out.buses.len();
        let mut direct = UnionFind::new(n);
        let mut same = UnionFind::new(n);
        for (i, bus) in out.buses.iter().enumerate() {
            for node in &bus.nodes {
                match *node {
                    Node::Tie { other_side, .. } => {
                        direct.join(i, other_side);
                        same.join(i, other_side);
                    }
                    Node::Translator { other_side, .. }
                    | Node::DiscreteTranslator { other_side, .. } => same.join(i, other_side),
                    _ => {}
                }
            }
        }
        out.direct_segments = direct.sets();
        out.same_bus_segments = same.sets();
        out.crossed = self.crossed(out);
    }

    /// The buses that an odd number of crossed ties joins to the main bus of their direct segment
    fn crossed(&self, i2c: &I2cBuses) -> BTreeSet<BusIdx> {
        let mut crossed = BTreeSet::new();
        for segment in &i2c.direct_segments {
            let mut todo: Vec<BusIdx> = i2c.main_bus(segment).into_iter().collect();
            let mut seen: BTreeSet<BusIdx> = todo.iter().copied().collect();
            while let Some(at) = todo.pop() {
                for node in &i2c.buses[at].nodes {
                    let Node::Tie {
                        scl_tie,
                        other_side,
                        ..
                    } = *node
                    else {
                        continue;
                    };
                    if !seen.insert(other_side) {
                        continue;
                    }
                    let other = &i2c.buses[other_side];
                    let swaps = part_on_net(self.board, scl_tie, other.sda)
                        && !part_on_net(self.board, scl_tie, other.scl);
                    if swaps != crossed.contains(&at) {
                        crossed.insert(other_side);
                    }
                    todo.push(other_side);
                }
            }
        }
        crossed
    }
}

/// A pull-up rail that goes nowhere (I2C-3): the rail has only the pull-up pair on it, or a third resistor that
/// ends on a net with nothing else
pub fn rail_goes_nowhere(board: &Board, classes: &PartClasses, pu: &PullUp) -> bool {
    match net_degree(board, pu.rail) {
        2 => true,
        3 => {
            let mut parts = net_parts(board, &[pu.rail]);
            parts.remove(&pu.scl);
            parts.remove(&pu.sda);
            let Some(third) = parts
                .into_iter()
                .find(|p| classes.is(*p, PartClass::Resistor))
            else {
                return false;
            };
            part_nets(board, third)
                .into_iter()
                .find(|n| *n != pu.rail)
                .is_some_and(|far| net_degree(board, far) == 1)
        }
        _ => false,
    }
}

pub(crate) struct UnionFind(Vec<usize>);

impl UnionFind {
    pub(crate) fn new(n: usize) -> UnionFind {
        UnionFind((0..n).collect())
    }

    fn root(&mut self, i: usize) -> usize {
        let mut r = i;
        while self.0[r] != r {
            r = self.0[r];
        }
        self.0[i] = r;
        r
    }

    pub(crate) fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.root(a), self.root(b));
        self.0[ra.max(rb)] = ra.min(rb);
    }

    /// The sets, each ordered, in order of their smallest member
    pub(crate) fn sets(&mut self) -> Vec<BTreeSet<usize>> {
        let mut by_root: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for i in 0..self.0.len() {
            let r = self.root(i);
            by_root.entry(r).or_default().insert(i);
        }
        by_root.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn union_find() {
        let mut u = UnionFind::new(5);
        u.join(3, 1);
        u.join(4, 3);
        let sets: Vec<Vec<usize>> = u
            .sets()
            .into_iter()
            .map(|s| s.into_iter().collect())
            .collect();
        assert_eq!(sets, [vec![0], vec![1, 3, 4], vec![2]]);
    }
}
