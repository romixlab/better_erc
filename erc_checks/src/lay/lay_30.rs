//! `LAY-30` Protection part far from its connector or after the branch

use super::NM_PER_MM;
use crate::conn::conn_1::external;
use crate::conn::protect::{clamps_on, net_names};
use crate::conn::{connectors, contacts};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::board::graph::{BoardCopper, Node};
use erc_analysis::board::path::Path;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::surge::surge_part;
use erc_model::layout::{BoardData, PadId};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Lay30;

static META: CheckMeta = CheckMeta {
    id: "LAY-30",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "branch",
            default: 0.5,
            unit: "mm",
            doc: "the longest track from the line to the pad of a protection part beside it",
            choices: &[],
        },
        Param {
            name: "distance",
            default: 15.0,
            unit: "mm",
            doc: "the track from the connector to the protection part from which it is listed",
            choices: &[],
        },
        Param {
            name: "ground",
            default: 3.0,
            unit: "mm",
            doc: "the track from the ground pad of a protection part to a via or a pour from which it is listed",
            choices: &[],
        },
    ],
};

/// A resistor in series below this leaves the line behind it part of the line to the connector, Ω
const SERIES_OHMS_MAX: f64 = 1_000.0;

/// A net that a strike on a connector reaches, and where it comes in
#[derive(Clone)]
struct Entry {
    net: NetId,
    /// The pads of the connector, or of the part in series that leads here
    pads: Vec<PadId>,
    /// The track from the connector to these pads, nm
    led: f64,
}

/// A protection part on the line of a connector
struct Guard {
    connector: PartId,
    part: PartId,
    /// The net of the contact
    line: NetId,
    entry: Entry,
    /// Its pads on the net of `entry`
    pads: Vec<PadId>,
    /// The track from the connector to the nearest of them, nm
    length: f64,
}

/// What is wrong with the place of a protection part, the worst first
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// The track gets to the protected part first
    After,
    /// It hangs off the line on a track of its own
    Branch,
    /// It is nearer to the protected part than to the connector
    Far,
}

/// A fault of one line
struct Found {
    fault: Fault,
    line: NetId,
    /// The part behind it that the strike gets to
    behind: PartId,
    /// The branch, or the track from the protection part to the one behind it, nm
    off: f64,
    /// The track from the connector, nm
    length: f64,
}

/// The pads of a part on a net
fn pads_on(board: &BoardCopper, part: PartId, net: NetId) -> Vec<PadId> {
    let layout = board.layout();
    let own = |id: &PadId| layout.footprint(layout.pad(*id).footprint).part == Some(part);
    board.pads_of(net).iter().copied().filter(own).collect()
}

/// The shortest way over tracks from one of `from` to one of `to`; `None` where it runs through a pour, in which the
/// parts have no order
fn shortest(board: &BoardCopper, net: NetId, from: &[PadId], to: &[PadId]) -> Option<Path> {
    let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
    pairs
        .filter_map(|(a, b)| board.path(net, a, b))
        .min_by(|a, b| a.length.total_cmp(&b.length))
        .filter(|path| !path.by_outline && !is_poured(board, path))
}

/// From the middle of a pad to its farther edge, nm: the part of a branch that is the pad itself
fn reach(board: &BoardCopper, pad: PadId) -> f64 {
    let size = board.layout().pad(pad).size;
    size.x.max(size.y) as f64 / 2.0
}

/// Whether the current of a path spreads in a pour
fn is_poured(board: &BoardCopper, path: &Path) -> bool {
    board.net(path.net).is_none_or(|copper| {
        let mut nodes = path.nodes.iter();
        nodes.any(|(node, _)| matches!(copper.nodes[*node], Node::Pour(_)))
    })
}

/// The TVS and zener diodes, varistors, gas tubes and spark gaps from a net to a ground. A chip's own clamp is none.
fn guards_on(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    let b = cx.board();
    let diodes = clamps_on(cx, net)
        .into_iter()
        .map(|clamp| clamp.part)
        .filter(|part| matches!(cx.classes().get(*part), PartClass::Diode { .. }));
    let is_surge = |part: &PartId| {
        surge_part(cx.view(), cx.classes().get(*part), *part).is_some()
            && part_nets(b, *part)
                .into_iter()
                .any(|far| cx.power().is_ground(far))
    };
    let others = net_pins(b, net).map(|pin| b.pin(pin).part);
    diodes
        .chain(others.filter(is_surge))
        .filter(|part| cx.fitted(*part))
        .collect()
}

/// What a part puts in the way of a strike from `net` to its other end, Ω; `None` where it lets none through, or the
/// other end is a ground or the rail of a signal. A resistor from a rail to a signal biases it.
fn series_ohms(cx: &Ctx, edge: &Edge, net: NetId) -> Option<f64> {
    let power = cx.power();
    let far = edge.far(net);
    let (from_rail, to_rail) = (power.is_power_net(net), power.is_power_net(far));
    let ohms = match edge.element {
        Element::Resistor(Some(ohms)) if ohms <= 0.0 => 0.0,
        Element::Resistor(Some(ohms)) if ohms < SERIES_OHMS_MAX && from_rail == to_rail => ohms,
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => 0.0,
        _ => return None,
    };
    let is_open = !power.is_ground(far) && !power.switching_nodes.contains(&far);
    (is_open && (from_rail || !to_rail)).then_some(ohms)
}

/// How a strike on a connector spreads over the parts in series: every net takes it over the least resistance. So a
/// terminating resistor between two lines of the connector leads nowhere.
struct Spread {
    /// By net: the resistance from the nearest contact, Ω, and the parts in series
    least: BTreeMap<NetId, (f64, usize)>,
    /// The nets from which it gets to a chip, on them or farther on
    to_chip: BTreeSet<NetId>,
}

impl Spread {
    fn of(cx: &Ctx, connector: PartId, lines: &BTreeSet<NetId>) -> Spread {
        let mut out = Spread {
            least: lines.iter().map(|net| (*net, (0.0, 0))).collect(),
            to_chip: BTreeSet::new(),
        };
        let mut open: VecDeque<NetId> = lines.iter().copied().collect();
        while let Some(net) = open.pop_front() {
            for edge in cx.conduction().edges_at(net) {
                if edge.part == connector || !cx.fitted(edge.part) {
                    continue;
                }
                let Some(new) = out.over(cx, edge, net) else {
                    continue;
                };
                let far = edge.far(net);
                if out.least.get(&far).is_none_or(|old| new < *old) {
                    out.least.insert(far, new);
                    open.push_back(far);
                }
            }
        }
        let b = cx.board();
        let has_chip = |net: NetId| {
            let mut parts = net_pins(b, net).map(|pin| b.pin(pin).part);
            parts.any(|part| cx.classes().get(part).is_ic() && cx.fitted(part))
        };
        // From the far ends back to the contacts
        let all = out.least.iter().map(|(net, least)| (*net, *least));
        let mut nets: Vec<(NetId, (f64, usize))> = all.collect();
        nets.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(b.1.1.cmp(&a.1.1)));
        for (net, _) in nets {
            let mut edges = cx.conduction().edges_at(net);
            let goes_on = edges.any(|edge| {
                edge.part != connector
                    && out.leads_on(cx, edge, net)
                    && out.to_chip.contains(&edge.far(net))
            });
            if goes_on || has_chip(net) {
                out.to_chip.insert(net);
            }
        }
        out
    }

    /// The way from the contacts to the other end of a part, over its end on `net`
    fn over(&self, cx: &Ctx, edge: &Edge, net: NetId) -> Option<(f64, usize)> {
        let (ohms, parts) = self.least.get(&net)?;
        Some((ohms + series_ohms(cx, edge, net)?, parts + 1))
    }

    /// Whether a strike on `net` gets to the other end of a part over this part first
    fn leads_on(&self, cx: &Ctx, edge: &Edge, net: NetId) -> bool {
        let least = self.least.get(&edge.far(net));
        cx.fitted(edge.part)
            && self
                .over(cx, edge, net)
                .is_some_and(|new| least.is_some_and(|least| new <= *least))
    }
}

/// The protection parts that a strike on one contact net gets to first, each with its way
fn guards(
    cx: &Ctx,
    board: &BoardCopper,
    spread: &Spread,
    connector: PartId,
    line: NetId,
) -> Vec<Guard> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::from([line]);
    let mut open = vec![Entry {
        net: line,
        pads: pads_on(board, connector, line),
        led: 0.0,
    }];
    while let Some(entry) = open.pop() {
        let parts = guards_on(cx, entry.net);
        if parts.is_empty() {
            for edge in cx.conduction().edges_at(entry.net) {
                let far = edge.far(entry.net);
                let goes_on = edge.part != connector && spread.leads_on(cx, edge, entry.net);
                if !goes_on || !seen.insert(far) {
                    continue;
                }
                let near = pads_on(board, edge.part, entry.net);
                if let Some(path) = shortest(board, entry.net, &entry.pads, &near) {
                    open.push(Entry {
                        net: far,
                        pads: pads_on(board, edge.part, far),
                        led: entry.led + path.length,
                    });
                }
            }
            continue;
        }
        let found = parts.into_iter().filter_map(|part| {
            let pads = pads_on(board, part, entry.net);
            let path = shortest(board, entry.net, &entry.pads, &pads)?;
            Some(Guard {
                connector,
                part,
                line,
                entry: entry.clone(),
                pads,
                length: entry.led + path.length,
            })
        });
        // A second one behind the first is there for what the first lets through
        out.extend(found.min_by(|a, b| a.length.total_cmp(&b.length)));
    }
    out
}

/// The parts on a net that a strike should not get to before the protection part: chips, and parts in series that
/// lead on to one
fn behind(cx: &Ctx, board: &BoardCopper, spread: &Spread, guard: &Guard) -> BTreeSet<PartId> {
    let b = cx.board();
    let net = guard.entry.net;
    let chips = net_pins(b, net)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.classes().get(*part).is_ic());
    let series = cx
        .conduction()
        .edges_at(net)
        .filter(|edge| spread.leads_on(cx, edge, net))
        .filter(|edge| spread.to_chip.contains(&edge.far(net)))
        .map(|edge| edge.part);
    let layout = board.layout();
    let part_of = |pad: &PadId| layout.footprint(layout.pad(*pad).footprint).part;
    let came_by: BTreeSet<PartId> = guard.entry.pads.iter().filter_map(part_of).collect();
    chips
        .chain(series)
        .filter(|part| cx.fitted(*part) && *part != guard.part && *part != guard.connector)
        .filter(|part| !came_by.contains(part))
        .collect()
}

/// Where a protection part sits on the ways from the connector to the parts behind it
fn fault(cx: &Ctx, board: &BoardCopper, spread: &Spread, guard: &Guard) -> Option<Found> {
    let nm = |name: &str| cx.param(&META, name) * NM_PER_MM;
    let (branch_max, distance) = (nm("branch"), nm("distance"));
    let net = guard.entry.net;
    let found = |fault, behind, off| Found {
        fault,
        line: guard.line,
        behind,
        off,
        length: guard.length,
    };
    let mut worst: Option<Found> = None;
    let mut keep = |new: Found| {
        let is_worse = worst.as_ref().is_none_or(|old| {
            new.fault < old.fault || (new.fault == old.fault && new.off > old.off)
        });
        if is_worse {
            worst = Some(new);
        }
    };
    for part in behind(cx, board, spread, guard) {
        let pads = pads_on(board, part, net);
        for from in &guard.entry.pads {
            let Some(path) = shortest(board, net, &[*from], &pads) else {
                continue;
            };
            let met = board
                .order(&path)
                .into_iter()
                .filter(|met| guard.pads.contains(&met.pad))
                .min_by(|a, b| a.off.total_cmp(&b.off));
            let Some(met) = met.filter(|met| met.off - reach(board, met.pad) > branch_max) else {
                continue;
            };
            // What leaves the way at its last pad comes after the part of that pad
            let is_last = met.along >= path.length - reach(board, path.to);
            let kind = if is_last { Fault::After } else { Fault::Branch };
            keep(found(kind, part, met.off));
        }
        let is_chip = cx.classes().get(part).is_ic();
        if is_chip
            && guard.length > distance
            && let Some(path) = shortest(board, net, &guard.pads, &pads)
            && path.length < guard.length
        {
            keep(found(Fault::Far, part, path.length));
        }
    }
    worst
}

/// A way to ground over tracks alone
struct Ground {
    net: NetId,
    /// To the first via or pour, nm; `None` where the tracks reach neither
    length: Option<f64>,
}

/// The ground of a protection part, where its best pad has no via or pour within `limit` nm. `None` too where a zone
/// without a current fill leaves it open.
fn far_ground(cx: &Ctx, board: &BoardCopper, part: PartId, limit: f64) -> Option<Ground> {
    let mut best: Option<Ground> = None;
    for net in part_nets(cx.board(), part) {
        if !cx.power().is_ground(net) {
            continue;
        }
        if !board.net(net)?.filled {
            return None;
        }
        for pad in pads_on(board, part, net) {
            let length = board.to_spread(pad).map(|spread| spread.length);
            if length.is_some_and(|length| length <= limit) {
                return None;
            }
            let reach = |length: Option<f64>| length.unwrap_or(f64::INFINITY);
            if best
                .as_ref()
                .is_none_or(|old| reach(length) < reach(old.length))
            {
                best = Some(Ground { net, length });
            }
        }
    }
    best
}

impl Check for Lay30 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each line of a connector that a cable or a plug goes into, the first protection part on it and the ways
    /// from the contact to the parts behind it. A part that the track reaches after a chip, on a branch, or nearer to
    /// the chip than to the connector is a warning, one for the lines of a part. A long track from the connector and
    /// a long track to ground are candidates.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let mut all: Vec<Guard> = Vec::new();
        let mut spreads: BTreeMap<PartId, Spread> = BTreeMap::new();
        for connector in connectors(cx) {
            if !external(cx, connector) {
                continue;
            }
            let lines: BTreeSet<NetId> = contacts(cx, connector)
                .into_iter()
                .map(|(_, net)| net)
                .filter(|net| !cx.power().is_ground(*net))
                .collect();
            let spread = Spread::of(cx, connector, &lines);
            for line in lines {
                all.extend(guards(cx, board, &spread, connector, line));
            }
            spreads.insert(connector, spread);
        }
        // A part on a line of two connectors belongs to the nearer one
        let mut nearest: BTreeMap<(PartId, NetId), (f64, PartId)> = BTreeMap::new();
        for guard in &all {
            let own = (guard.length, guard.connector);
            let best = nearest.entry((guard.part, guard.entry.net)).or_insert(own);
            if own.0 < best.0 {
                *best = own;
            }
        }
        let mut by_part: BTreeMap<(PartId, PartId), Vec<&Guard>> = BTreeMap::new();
        for guard in &all {
            if nearest[&(guard.part, guard.entry.net)].1 == guard.connector {
                by_part
                    .entry((guard.part, guard.connector))
                    .or_default()
                    .push(guard);
            }
        }
        let mut out = Vec::new();
        for ((_, connector), own) in &by_part {
            let spread = &spreads[connector];
            let found: Vec<Found> = own
                .iter()
                .filter_map(|guard| fault(cx, board, spread, guard))
                .collect();
            if found.is_empty() {
                out.extend(far(cx, own));
            } else {
                out.extend(misplaced(cx, own, &found));
            }
        }
        let parts: BTreeSet<PartId> = by_part.keys().map(|(part, _)| *part).collect();
        if !board.layout().states.has(BoardData::Fills) && !parts.is_empty() {
            cx.note(
                "LAY-30 does not look at the ground of the protection parts: the board file states no filled zones"
                    .to_owned(),
            );
            return out;
        }
        let limit = cx.param(&META, "ground") * NM_PER_MM;
        for part in parts {
            out.extend(far_ground(cx, board, part, limit).and_then(|g| long_ground(cx, part, &g)));
        }
        out
    }
}

/// A length as the messages give it, to 0.1 mm
fn mm(cx: &Ctx, nm: f64) -> String {
    cx.units()
        .len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000)
}

fn from_board(cx: &Ctx) -> Option<Provenance> {
    let layout = cx.board().layout.as_ref()?;
    Some(Provenance::Board {
        file: layout.file.clone(),
    })
}

/// A protection part in the wrong place, for all its lines that are
fn misplaced(cx: &Ctx, own: &[&Guard], found: &[Found]) -> Option<Finding> {
    let b = cx.board();
    let guard = own.first()?;
    let worst = found.iter().min_by(|a, b| {
        let off = b.off.total_cmp(&a.off);
        a.fault.cmp(&b.fault).then(off)
    })?;
    let name = |part: PartId| b.part(part).designator.as_str();
    let (part, connector, behind) = (name(guard.part), name(guard.connector), name(worst.behind));
    let lines: BTreeSet<NetId> = found.iter().map(|f| f.line).collect();
    let on = net_names(cx, &lines);
    let off = mm(cx, worst.off);
    let (message, param) = match worst.fault {
        Fault::After => (
            format!(
                "{part} comes {off} of track after {behind} on {on} from {connector}: a strike gets to {behind} first"
            ),
            "branch",
        ),
        Fault::Branch => (
            format!(
                "{part} hangs on a branch of {off} off {on} between {connector} and {behind}: the line should run \
                 through its pad"
            ),
            "branch",
        ),
        Fault::Far => (
            format!(
                "{part} on {on} is {} of track from {connector} and only {off} from {behind}, which it protects",
                mm(cx, worst.length)
            ),
            "distance",
        ),
    };
    let source = from_board(cx)?;
    Some(
        cx.finding(&META)
            .parts([guard.part, guard.connector])
            .related_parts(found.iter().map(|f| f.behind))
            .related_nets(lines.iter().copied())
            .message(message)
            .fact("track from the connector", mm(cx, worst.length), source)
            .fact(
                param,
                mm(cx, cx.param(&META, param) * NM_PER_MM),
                cx.param_source(&META, param),
            )
            .fix(
                "place the protection part right at the connector and run each line from the contact through its pad \
                 and on to the protected part",
            )
            .build(),
    )
}

/// A protection part in the right order, with a long track from the connector
fn far(cx: &Ctx, own: &[&Guard]) -> Option<Finding> {
    let limit = cx.param(&META, "distance") * NM_PER_MM;
    let long: Vec<&&Guard> = own.iter().filter(|guard| guard.length > limit).collect();
    let worst = long.iter().max_by(|a, b| a.length.total_cmp(&b.length))?;
    let b = cx.board();
    let lines: BTreeSet<NetId> = long.iter().map(|guard| guard.line).collect();
    Some(
        cx.finding(&META)
            .parts([worst.part, worst.connector])
            .related_nets(lines.iter().copied())
            .message(format!(
                "{} on {} is {} of track from {}: a strike passes all of it before it is clamped",
                b.part(worst.part).designator,
                net_names(cx, &lines),
                mm(cx, worst.length),
                b.part(worst.connector).designator,
            ))
            .fact(
                "track from the connector",
                mm(cx, worst.length),
                from_board(cx)?,
            )
            .fact(
                "distance",
                mm(cx, limit),
                cx.param_source(&META, "distance"),
            )
            .fix("move the protection part to the connector, as close as the board's rules allow")
            .candidate()
            .build(),
    )
}

/// A protection part whose ground pad has no via or pour near it
fn long_ground(cx: &Ctx, part: PartId, ground: &Ground) -> Option<Finding> {
    let b = cx.board();
    let (part_name, net) = (&b.part(part).designator, &b.net(ground.net).name);
    let length = ground.length.map(|length| mm(cx, length));
    let message = match &length {
        Some(length) => {
            format!("{part_name} reaches {net} over {length} of track before the first via or pour")
        }
        None => format!("{part_name} reaches {net} over tracks alone, with no via or pour"),
    };
    let limit = cx.param(&META, "ground") * NM_PER_MM;
    Some(
        cx.finding(&META)
            .part(part)
            .key("ground")
            .related_nets([ground.net])
            .message(format!(
                "{message}: each millimetre adds to the clamped voltage"
            ))
            .fact(
                "track to ground",
                length.unwrap_or_else(|| "no via or pour".to_owned()),
                from_board(cx)?,
            )
            .fact("ground", mm(cx, limit), cx.param_source(&META, "ground"))
            .fix("put vias to the ground plane right at the ground pad of the protection part")
            .candidate()
            .build(),
    )
}

inventory::submit!(Registered(&Lay30));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    // D2 behind U2, D3 on a branch, D4 beside U4 and far from J4, D8 (an array) on branches of both lines of J8 are
    // wrong. D5 far from J5 and D6 with a long track to ground are candidates. Right: D1 on the way, D7 on the way
    // behind a ferrite bead.
    #[test]
    fn protection_parts_on_the_way() {
        let found = fingerprints(&super::Lay30, "lay-30_protection_order");
        let wanted = [
            "LAY-30:part D2|part J2",
            "LAY-30:part D3|part J3",
            "LAY-30:part D4|part J4",
            "LAY-30:part D5|part J5",
            "LAY-30:part D6",
            "LAY-30:part D8|part J8",
        ];
        assert_eq!(found, wanted);
    }

    // D6 comes after a resistor in series. Right, all before the chip: D1 and D2 after the 120 Ω between their lines,
    // D3 before the 680 Ω that biases its line from a contact of the connector, D4 and D5 after a split termination.
    #[test]
    fn resistors_that_lead_nowhere() {
        let found = fingerprints(&super::Lay30, "lay-30_line_resistors");
        assert_eq!(found, ["LAY-30:part D6|part J4"]);
    }
}
