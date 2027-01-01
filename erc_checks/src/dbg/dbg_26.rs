//! `DBG-26` JTAG chain broken or across unlike IO voltages

use super::jtag_taps::{Line, Tap, groups, taps};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dbg26;

static META: CheckMeta = CheckMeta {
    id: "DBG-26",
    category: "DBG",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The most pins of a debug connector (the 20-pin ARM JTAG header). One with more is a board connector.
const PROBE_PINS_MAX: usize = 20;

impl Check for Dbg26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts with a whole JTAG port, by what their five lines are wired to: those linked TDO to TDI have to share
    /// TCK and TMS, and those that share TCK and TMS have to be linked. A line with a switch, a mux or an unknown IC
    /// on it is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let taps = taps(cx);
        let mut out = Vec::new();
        for chain in chains(&taps) {
            out.extend(unlike_clocks(cx, &taps, &chain));
        }
        for group in groups(&taps) {
            let group: Vec<&Tap> = group.iter().map(|i| &taps[*i]).collect();
            out.extend(open_ends(cx, &group));
            out.extend(joined_outputs(cx, &group));
            out.extend(missing_part(cx, &group));
            out.extend(missing_board(cx, &group));
        }
        for tap in taps.iter().filter(|tap| tap.fitted) {
            out.extend(bridged(cx, tap));
            out.extend(held_in_reset(cx, tap));
        }
        out.extend(unlike_voltages(cx, &taps));
        out
    }
}

/// The fitted parts linked TDO to TDI, in groups of two and more, as indices into `taps`
fn chains(taps: &[Tap]) -> Vec<Vec<usize>> {
    let linked = |a: &Tap, b: &Tap| a.tdo.same(&b.tdi) || b.tdo.same(&a.tdi);
    let mut left: Vec<usize> = (0..taps.len()).filter(|i| taps[*i].fitted).collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut chain = vec![first];
        let mut next = 0;
        while let Some(at) = chain.get(next).copied() {
            next += 1;
            let (more, rest): (Vec<usize>, Vec<usize>) =
                left.iter().partition(|i| linked(&taps[at], &taps[**i]));
            chain.extend(more);
            left = rest;
        }
        if chain.len() > 1 {
            chain.sort_unstable();
            out.push(chain);
        }
    }
    out
}

/// Parts linked TDO to TDI where TCK or TMS of some is another line than that of most
fn unlike_clocks(cx: &Ctx, taps: &[Tap], chain: &[usize]) -> Option<Finding> {
    let lines = |tap: &Tap| {
        (
            tap.clock.nets.first().copied(),
            tap.mode.nets.first().copied(),
        )
    };
    let unsure = |tap: &Tap| {
        let unknown = |line: &Line| line.unsure || line.power;
        unknown(&tap.clock) || unknown(&tap.mode) || tap.tdi.unsure || tap.tdo.unsure
    };
    if chain.iter().any(|i| unsure(&taps[*i])) {
        return None;
    }
    let mut by_lines: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for i in chain {
        by_lines.entry(lines(&taps[*i])).or_default().push(*i);
    }
    if by_lines.len() < 2 {
        return None;
    }
    let most = by_lines
        .values()
        .max_by_key(|members| (members.len(), std::cmp::Reverse(members[0])))?;
    let (right, wrong): (Vec<&Tap>, Vec<&Tap>) = (
        most.iter().map(|i| &taps[*i]).collect(),
        chain
            .iter()
            .filter(|i| !most.contains(i))
            .map(|i| &taps[*i])
            .collect(),
    );
    let reference = right.first()?;
    let pins: Vec<PinId> = wrong
        .iter()
        .flat_map(|tap| {
            let clock = (!tap.clock.same(&reference.clock)).then_some(tap.clock.pin);
            let mode = (!tap.mode.same(&reference.mode)).then_some(tap.mode.pin);
            clock.into_iter().chain(mode)
        })
        .collect();
    let crossed = wrong
        .iter()
        .any(|tap| tap.clock.same(&reference.mode) && tap.mode.same(&reference.clock));
    let how = if crossed {
        "TCK and TMS are wired across"
    } else {
        "they have other TCK or TMS lines"
    };
    let parts = |taps: &[&Tap]| designators(cx, taps.iter().map(|tap| tap.part));
    Some(
        finding(cx, &pins)
            .related_parts(right.iter().map(|tap| tap.part))
            .message(format!(
                "{} linked TDO to TDI with {}, but {how}: {}. Data does not shift through the chain",
                parts(&wrong),
                parts(&right),
                pin_list(cx, &pins),
            ))
            .fix("one TCK and one TMS for all parts of a chain")
            .build(),
    )
}

/// A finding on these pins and their nets
fn finding<'c, 'a>(cx: &'c Ctx<'a>, pins: &[PinId]) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    cx.finding(&META)
        .pins(pins.iter().copied())
        .related_nets(pins.iter().filter_map(|pin| b.pin(*pin).net))
}

/// Of two and more fitted parts on one TCK and TMS, the TDI and TDO pins that lead nowhere
fn open_ends(cx: &Ctx, group: &[&Tap]) -> Option<Finding> {
    let fitted: Vec<&&Tap> = group.iter().filter(|tap| tap.fitted).collect();
    if fitted.len() < 2 {
        return None;
    }
    let pins: Vec<PinId> = fitted
        .iter()
        .flat_map(|tap| {
            let tdi = (tap.tdi.is_open() || tap.tdi.power).then_some(tap.tdi.pin);
            let tdo = (tap.tdo.is_open() && !tap.tdo.power).then_some(tap.tdo.pin);
            tdi.into_iter().chain(tdo)
        })
        .collect();
    if pins.is_empty() {
        return None;
    }
    Some(
        finding(cx, &pins)
            .related_parts(fitted.iter().map(|tap| tap.part))
            .message(format!(
                "{} share TCK and TMS, but {} lead to no other JTAG pin, connector or test point: the chain is open there",
                designators(cx, fitted.iter().map(|tap| tap.part)),
                pin_list(cx, &pins),
            ))
            .fix("TDO of each part to TDI of the next, the first TDI and the last TDO to the debug connector")
            .build(),
    )
}

/// TDO pins joined of fitted parts that share TCK and TMS, so that both shift out at once
fn joined_outputs(cx: &Ctx, group: &[&Tap]) -> Vec<Finding> {
    let mut by_line: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    for tap in group.iter().filter(|tap| tap.fitted && !tap.tdo.power) {
        if let Some(net) = tap.tdo.nets.first() {
            by_line.entry(*net).or_default().push(tap.tdo.pin);
        }
    }
    by_line
        .into_values()
        .filter(|pins| pins.len() > 1)
        .map(|pins| {
            finding(cx, &pins)
                .message(format!(
                    "the outputs {} are joined while their parts share TCK and TMS: they drive against each other in every shift",
                    pin_list(cx, &pins),
                ))
                .fix("TDO of each part to TDI of the next, or a TMS of its own for each part")
                .build()
        })
        .collect()
}

/// Unfitted parts in the chain of a fitted one, without a link from their TDI to their TDO or a fitted part in their
/// place
fn missing_part(cx: &Ctx, group: &[&Tap]) -> Option<Finding> {
    let replaced = |gap: &Tap| {
        group
            .iter()
            .any(|tap| tap.fitted && tap.tdi.same(&gap.tdi) && tap.tdo.same(&gap.tdo))
    };
    let missing: Vec<&&Tap> = group
        .iter()
        .filter(|tap| {
            !tap.fitted
                && !replaced(tap)
                && !tap.tdi.same(&tap.tdo)
                && ![&tap.tdi, &tap.tdo]
                    .iter()
                    .any(|line| line.power || line.others.is_empty() || line.unsure)
        })
        .collect();
    let in_chain = |tap: &Tap| {
        missing
            .iter()
            .any(|gap| gap.tdi.same(&tap.tdo) || gap.tdo.same(&tap.tdi))
    };
    let cut: Vec<PartId> = group
        .iter()
        .filter(|tap| tap.fitted && in_chain(tap))
        .map(|tap| tap.part)
        .collect();
    if cut.is_empty() {
        return None;
    }
    let pins: Vec<PinId> = missing
        .iter()
        .flat_map(|tap| [tap.tdi.pin, tap.tdo.pin])
        .collect();
    let links: BTreeSet<PartId> = missing
        .iter()
        .flat_map(|tap| unfitted_links(cx, &tap.tdi, &tap.tdo))
        .collect();
    let fix = if links.is_empty() {
        "a 0 Ω resistor between TDI and TDO at the part, fitted where the part is not".to_owned()
    } else {
        format!(
            "fit {} where the part is not fitted",
            designators(cx, links.iter().copied())
        )
    };
    Some(
        finding(cx, &pins)
            .parts(missing.iter().map(|tap| tap.part))
            .related_parts(cut.iter().copied().chain(links))
            .message(format!(
                "without {}, which is not fitted, nothing links TDI to TDO in its place ({}): the JTAG chain with {} is open",
                designators(cx, missing.iter().map(|tap| tap.part)),
                pin_list(cx, &pins),
                designators(cx, cut),
            ))
            .fix(fix)
            .build(),
    )
}

/// The unfitted parts with a pin on both lines: a place for a link
fn unfitted_links(cx: &Ctx, a: &Line, b: &Line) -> Vec<PartId> {
    let board = cx.board();
    let parts = |line: &Line| -> BTreeSet<PartId> {
        line.nets
            .iter()
            .flat_map(|net| net_pins(board, *net))
            .map(|pin| board.pin(pin).part)
            .filter(|part| !cx.fitted(*part) && !cx.classes().get(*part).is_ic())
            .collect()
    };
    parts(a).intersection(&parts(b)).copied().collect()
}

/// A TDO that leads to a board connector only, on a chain that has a debug connector: without the other board the
/// chain is open. One with a place for a link, or with a linked board in the design, is right.
fn missing_board(cx: &Ctx, group: &[&Tap]) -> Vec<Finding> {
    let b = cx.board();
    let pins_of = |part: PartId| b.part(part).pins.len();
    let linked = |part: PartId| {
        let here = (cx.board_id, part);
        cx.design.links.iter().any(|l| l.a == here || l.b == here)
    };
    let mut out = Vec::new();
    for tap in group.iter().filter(|tap| tap.fitted && !tap.tdo.unsure) {
        let on_clock = tap.clock.connectors(cx);
        let probe = on_clock.iter().any(|part| pins_of(*part) <= PROBE_PINS_MAX);
        let ends = tap.tdo.connectors(cx);
        let Some(connector) = ends.first().copied() else {
            continue;
        };
        if !probe
            || ends.len() != tap.tdo.others.len()
            || ends.len() != 1
            || pins_of(connector) <= PROBE_PINS_MAX
            || !on_clock.contains(&connector)
            || linked(connector)
            || may_be_linked(cx, &tap.tdo, connector)
        {
            continue;
        }
        out.push(
            finding(cx, &[tap.tdo.pin])
                .part(connector)
                .severity(Severity::Warning)
                .message(format!(
                    "the JTAG chain goes from {} over the connector {}, and nothing links it there while no board is plugged in",
                    pin_list(cx, &[tap.tdo.pin]),
                    b.part(connector).designator,
                ))
                .fix("a jumper, a 0 Ω resistor or a switch on the board's presence pin that takes TDO past the connector")
                .build(),
        );
    }
    out
}

/// Whether a part, fitted or not, leads from the line to another pin of the connector
fn may_be_linked(cx: &Ctx, line: &Line, connector: PartId) -> bool {
    let b = cx.board();
    let returns: BTreeSet<NetId> = b
        .part(connector)
        .pins
        .iter()
        .filter_map(|pin| b.pin(*pin).net)
        .filter(|net| !line.nets.contains(net) && !cx.power().is_power_net(*net))
        .collect();
    line.nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| *part != connector && !cx.classes().get(*part).is_ic())
        .any(|part| {
            let mut nets = b.part(part).pins.iter().filter_map(|pin| b.pin(*pin).net);
            nets.any(|net| returns.contains(&net))
        })
}

/// TDI and TDO of a fitted part on one line: its bypass is fitted too
fn bridged(cx: &Ctx, tap: &Tap) -> Option<Finding> {
    if !tap.tdi.same(&tap.tdo) {
        return None;
    }
    let pins = [tap.tdi.pin, tap.tdo.pin];
    Some(
        finding(cx, &pins)
            .message(format!(
                "{} are joined while the part is fitted: its output works against the one that drives its input",
                pin_list(cx, &pins),
            ))
            .fix("fit the link between TDI and TDO only where the part is not fitted")
            .build(),
    )
}

/// nTRST straight on ground at a part whose JTAG port is in use
fn held_in_reset(cx: &Ctx, tap: &Tap) -> Option<Finding> {
    let b = cx.board();
    let grounded: Vec<PinId> = tap
        .reset
        .iter()
        .copied()
        .filter(|pin| b.pin(*pin).net.is_some_and(|net| cx.power().is_ground(net)))
        .collect();
    let in_use = [&tap.clock, &tap.mode, &tap.tdi, &tap.tdo]
        .iter()
        .all(|line| !line.others.is_empty());
    if grounded.is_empty() || !in_use {
        return None;
    }
    Some(
        finding(cx, &grounded)
            .message(format!(
                "{} is tied to ground: the JTAG port stays in reset, though its other lines are wired",
                pin_list(cx, &grounded),
            ))
            .fix("a pull-down of 1 to 10 kΩ where the probe drives nTRST, else the power-on reset")
            .build(),
    )
}

/// TCK and TMS pins on one net whose parts have IO supplies so far apart that no level of the probe suits both
fn unlike_voltages(cx: &Ctx, taps: &[Tap]) -> Vec<Finding> {
    let b = cx.board();
    let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    for tap in taps.iter().filter(|tap| tap.fitted) {
        for line in [&tap.clock, &tap.mode] {
            if let Some(net) = b.pin(line.pin).net.filter(|_| !line.power) {
                by_net.entry(net).or_default().push(line.pin);
            }
        }
    }
    // One finding for the low parts and their high neighbours, whether TCK, TMS or both join them
    let mut by_parts: BTreeMap<(PartId, PartId), (Vec<PinId>, Clash)> = BTreeMap::new();
    for pins in by_net.values() {
        for low in pins {
            let clash = pins
                .iter()
                .filter_map(|high| Some((*high, Clash::of(cx, *low, *high)?)))
                .next();
            if let Some((high, clash)) = clash {
                let parts = (b.pin(*low).part, b.pin(high).part);
                let (pins, _) = by_parts.entry(parts).or_insert((Vec::new(), clash));
                pins.push(*low);
            }
        }
    }
    let volts = |v: f64| format_si(v, Unit::Volt);
    by_parts
        .into_iter()
        .map(|((_, high), (pins, clash))| {
            finding(cx, &pins)
                .related_parts([high])
                .message(format!(
                    "{} with an IO supply of {} on the JTAG lines of {} with {}: a probe at {} exceeds the {} the pin takes, and one at {} does not reach the {} that {} needs for a high",
                    pin_list(cx, &pins),
                    volts(clash.low_supply),
                    b.part(high).designator,
                    volts(clash.high_supply),
                    volts(clash.high_supply),
                    volts(clash.low_max.value),
                    volts(clash.low_supply),
                    volts(clash.high_vih.value),
                    b.part(high).designator,
                ))
                .fact(
                    "highest voltage on the pin",
                    volts(clash.low_max.value),
                    clash.low_max.source.clone(),
                )
                .fact(
                    "input high level",
                    volts(clash.high_vih.value),
                    clash.high_vih.source.clone(),
                )
                .fix("a level translator for TCK, TMS and TDO between the parts, or one IO supply for all JTAG banks")
                .build()
        })
        .collect()
}

/// Why no level of one probe suits two inputs on one net
struct Clash {
    low_supply: f64,
    high_supply: f64,
    low_max: erc_model::Fact<f64>,
    high_vih: erc_model::Fact<f64>,
}

impl Clash {
    /// The clash between an input at a low and one at a high supply; `None` when one level suits both, or when a
    /// supply, the limit of the one or the threshold of the other is not known
    fn of(cx: &Ctx, low: PinId, high: PinId) -> Option<Clash> {
        let (low, high) = (cx.pins().get(low)?, cx.pins().get(high)?);
        let supply = |pin: &erc_analysis::pins::Pin| cx.power().volts(pin.supply.as_ref()?.value);
        let (low_supply, high_supply) = (supply(low)?, supply(high)?);
        let low_max = low.highest_volts(Some(low_supply))?;
        let vih = high.vih.as_ref()?;
        let level = vih.value.volts(Some(high_supply))?;
        let high_vih = vih.clone().map(|_| level);
        (low_max.value < high_supply && low_supply < high_vih.value).then_some(Clash {
            low_supply,
            high_supply,
            low_max,
            high_vih,
        })
    }
}

inventory::submit!(Registered(&Dbg26));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    #[test]
    fn broken_chains() {
        // U2 hangs on the TMS and TCK of U1 the wrong way round; TDO of U3 and TDI of U4 are open; U6 is not fitted
        // between U5 and U7, and R1 that would link it neither; TRST of U8 is on ground. Right: U9 and U10 in a chain,
        // where R2 links the unfitted U11
        let found = fingerprints(&super::Dbg26, "dbg-26_jtag_chains");
        assert_eq!(
            found,
            [
                "DBG-26:part U6|pin U6.5|pin U6.6",
                "DBG-26:pin U2.3|pin U2.4",
                "DBG-26:pin U3.6|pin U4.5",
                "DBG-26:pin U8.7",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_fitted_part_in_place_of_another() {
        // U7 is not fitted, and U6 is in its place on the same lines
        let found = fingerprints(&super::Dbg26, "dbg-28_shared_debug_lines");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn parts_of_unlike_supplies() {
        let mut opts = with_project("dbg-26_jtag_voltages");
        let data = "[docs]\nX = \"Example\"\n[[part]]\nname = \"EX300\"\nmatch = [\"EX300*\"]\n\
                    [[part.pin]]\nnames = [\"TCK\", \"TMS\", \"TDI\", \"TRST\"]\nsupply = \"VCCIO\"\n\
                    abs_max = { above_supply = 0.3 }\nvih = { of_supply = 0.7 }\nvil = { of_supply = 0.3 }\n\
                    doc = \"X p. 1\"\n";
        opts.config
            .part_files
            .insert("ex300.toml".to_owned(), data.to_owned());
        // U2 at 1.8 V shares TCK and TMS with U1 at 3.3 V. J2 takes the chain of U3 and U4 to a board that may be
        // absent. Right: U5 and U6, where a jumper passes J4
        let found = fingerprints_with(&super::Dbg26, "dbg-26_jtag_voltages", &opts);
        assert_eq!(
            found,
            ["DBG-26:part J2|pin U4.6", "DBG-26:pin U2.3|pin U2.4"],
            "{found:?}"
        );
    }
}
