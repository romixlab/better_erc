//! `LOGIC-1` GPIO connections that contradict each other

use crate::io::io_default::{Live, Supply, clashing, one_rail, supplies};
use crate::io::io_levels::ports;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::Drive;
use erc_analysis::power_states::{ALL_ON, Control};
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Logic1;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-1",
    category: "LOGIC",
    severity: Severity::Error,
    tier: Tier::Judgement,
    scope: Scope::Board,
    // Only supplies need the power states, and without a source none of them counts as on: outputs are judged anyway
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

/// What one output switches: a part, with the level it works at
#[derive(Clone, Copy)]
struct Load {
    part: PartId,
    /// The pin that takes the level: an enable, a reset, a gate. `None` for a supply switched by a circuit.
    pin: Option<PinId>,
    high: bool,
    /// The net it brings power to
    feeds: Option<NetId>,
}

impl Check for Logic1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Candidates of two kinds. An output whose high level turns one part on and another one off, unless the two are
    /// alternatives: supplies of one rail, or parts that share a signal. And a rail that two outputs switch different
    /// supplies onto, where current passes from one supply into the other while both are on.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out: Vec<Finding> = (0..cx.board().nets.len())
            .map(NetId::from_index)
            .filter_map(|net| opposed_loads(cx, net))
            .collect();
        out.extend(joined_supplies(cx));
        out
    }
}

/// The candidate on a line that turns parts on and others off
fn opposed_loads(cx: &Ctx, net: NetId) -> Option<Finding> {
    let b = cx.board();
    if cx.power().is_power_net(net) {
        return None;
    }
    let drivers: Vec<PinId> = net_pins(b, net).filter(|pin| drives(cx, *pin)).collect();
    let [driver] = drivers[..] else {
        return None;
    };
    let loads = loads(cx, driver, net);
    let is_opposed = |one: &Load, other: &Load| {
        one.high != other.high && one.part != other.part && !is_alternative(cx, one, other, net)
    };
    let of_level = |high: bool| -> Vec<Load> {
        let own = loads.iter().filter(|l| l.high == high);
        own.filter(|l| loads.iter().any(|other| is_opposed(l, other)))
            .copied()
            .collect()
    };
    let (high, low) = (of_level(true), of_level(false));
    if high.is_empty() || low.is_empty() {
        return None;
    }
    let parts = |loads: &[Load]| -> BTreeSet<PartId> { loads.iter().map(|l| l.part).collect() };
    let pins = high.iter().chain(&low).filter_map(|l| l.pin);
    Some(
        cx.finding(&META)
            .net(net)
            .pin(driver)
            .related_parts(parts(&high))
            .related_parts(parts(&low))
            .related_pins(pins)
            .message(format!(
                "{} on {}: high turns {} on and {} off, low the other way round, so they never work together",
                pin_list(cx, &[driver]),
                b.net(net).name,
                designators(cx, parts(&high)),
                designators(cx, parts(&low)),
            ))
            .fix("an output for each of them where both are needed at once; nothing where they are alternatives")
            .candidate()
            .build(),
    )
}

/// Whether a pin is an output that a controller sets: a port of its own, or the output of an I/O expander, register or
/// other IC
fn drives(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.fitted(part)
        && (ports(cx).is_port(pin)
            || cx.classes().get(part).is_ic()
                && !matches!(cx.pins().drive(pin), None | Some(Drive::Input)))
}

/// What an output switches: the pins with a level to work at on its line, also behind a series part, and the supplies
/// that the line turns on through transistors
fn loads(cx: &Ctx, driver: PinId, net: NetId) -> Vec<Load> {
    let b = cx.board();
    let own = b.pin(driver).part;
    let mut out: BTreeMap<PartId, Load> = BTreeMap::new();
    for feed in cx.power_states().driven(driver) {
        // Two conditions together have no level that turns the supply on
        if let (Control::Driven { high, .. }, None) = (&feed.control.value, &feed.terms)
            && !feed.control.source.is_estimate()
        {
            out.entry(feed.part).or_insert(Load {
                part: feed.part,
                pin: feed.enable,
                high: *high,
                feeds: Some(feed.to),
            });
        }
    }
    let far = series_neighbours(cx.view(), cx.classes(), cx.power(), net);
    let nets = far.into_iter().map(|(_, far)| far).chain([net]);
    for pin in nets.flat_map(|net| net_pins(b, net)) {
        let part = b.pin(pin).part;
        let Some(high) = cx.pins().what(pin).and_then(|what| what.runs_high()) else {
            continue;
        };
        if part != own && cx.fitted(part) {
            out.entry(part).or_insert(Load {
                part,
                pin: Some(pin),
                high,
                feeds: cx.power_tree().of_part(part).find_map(|c| c.output),
            });
        }
    }
    out.into_values().collect()
}

/// Whether two loads stand in for each other: they supply one rail, or carry one signal, as the two sides of a selector
/// or two buffers of one line do
fn is_alternative(cx: &Ctx, one: &Load, other: &Load, line: NetId) -> bool {
    if let (Some(a), Some(c)) = (one.feeds, other.feeds)
        && one_rail(cx, a).contains(&c)
    {
        return true;
    }
    let signals = |load: &Load| {
        let mut nets = part_nets(cx.board(), load.part);
        nets.retain(|net| *net != line && !cx.power().is_power_net(*net));
        nets
    };
    !signals(one).is_disjoint(&signals(other))
}

/// The candidates on rails that several outputs switch supplies onto, one for each set of outputs
fn joined_supplies(cx: &Ctx) -> Vec<Finding> {
    let states = cx.power_states();
    let Some(live) = all_on(cx) else {
        return Vec::new();
    };
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for i in &live.switched {
        let to = states.feeds[*i].to;
        if seen.contains(&to) {
            continue;
        }
        let rail = one_rail(cx, to);
        seen.extend(&rail);
        let switched: Vec<Supply> = supplies(cx, &live, &rail)
            .into_iter()
            .filter(|s| !drivers(cx, s).is_empty())
            .collect();
        let found = clashing(cx, switched);
        let by: Vec<BTreeSet<PinId>> = found.iter().map(|s| drivers(cx, s)).collect();
        let is_apart = by
            .iter()
            .enumerate()
            .all(|(i, own)| by.iter().skip(i + 1).all(|other| own.is_disjoint(other)));
        // One output that switches both is an interlock
        if found.len() > 1 && is_apart {
            out.push(joined(cx, to, &found));
        }
    }
    out
}

/// The board with each switch on
fn all_on(cx: &Ctx) -> Option<Live> {
    let states = cx.power_states();
    let state = states.states.iter().find(|s| s.name == ALL_ON)?;
    let feeds = states.feeds.iter().enumerate();
    let known = |control: &Control| matches!(control, Control::Always | Control::Driven { .. });
    let on = feeds.filter(|(_, f)| f.terms.is_none() && known(&f.control.value));
    let on = on.filter(|(_, f)| !f.control.source.is_estimate());
    let on: Vec<_> = on.collect();
    let is_driven = |control: &Control| matches!(control, Control::Driven { .. });
    let switched = on.iter().filter(|(_, f)| is_driven(&f.control.value));
    let nets = (0..cx.board().nets.len()).map(NetId::from_index);
    Some(Live {
        feeds: on.iter().map(|(i, _)| *i).collect(),
        switched: switched.map(|(i, _)| *i).collect(),
        nets: nets.filter(|net| state.is_on(*net)).collect(),
    })
}

/// The outputs of controllers and other ICs that switch a supply
fn drivers(cx: &Ctx, supply: &Supply) -> BTreeSet<PinId> {
    let feeds = supply.way.iter().map(|i| &cx.power_states().feeds[*i]);
    let pins = feeds.filter_map(|feed| match feed.control.value {
        Control::Driven { driver, .. } => Some(driver),
        _ => None,
    });
    pins.filter(|pin| drives(cx, *pin)).collect()
}

fn joined(cx: &Ctx, rail: NetId, supplies: &[Supply]) -> Finding {
    let b = cx.board();
    let pins: BTreeSet<PinId> = supplies.iter().flat_map(|s| drivers(cx, s)).collect();
    let pins: Vec<PinId> = pins.into_iter().collect();
    let feeds = &cx.power_states().feeds;
    let parts = supplies.iter().flat_map(|s| &s.way).map(|i| feeds[*i].part);
    let names: Vec<&str> = supplies
        .iter()
        .map(|s| b.net(s.origin).name.as_str())
        .collect();
    cx.finding(&META)
        .net(rail)
        .pins(pins.iter().copied())
        .related_parts(parts)
        .related_nets(supplies.iter().map(|s| s.origin))
        .message(format!(
            "{} each switch a supply onto {}, {}: only what sets them keeps two from being on at once, and then one supply drives current into the other",
            pin_list(cx, &pins),
            b.net(rail).name,
            and_list(&names),
        ))
        .fix("one output that selects the supply, a gate that lets only one switch on, or switches that block reverse current")
        .candidate()
        .build()
}

inventory::submit!(Registered(&Logic1));

#[cfg(test)]
mod tests {
    #[test]
    fn outputs_that_contradict() {
        // PA0 of U1 enables the regulator U3 and shuts down the one of U4; PA1 and PA2 each switch a supply onto one
        // rail. Right: PA3 enables U5 and U6 together, PA4 selects between the buffers U7 and U8 of one line, PA5
        // switches both supplies of a rail in turn
        let found = crate::testing::fingerprints(&super::Logic1, "logic-1_contradicting_outputs");
        assert_eq!(
            found,
            [
                "LOGIC-1:net +VIO_A|pin U1.4|pin U1.5",
                "LOGIC-1:net /MODE|pin U1.3"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn loads_on_a_board_without_a_source() {
        // J1 is moved off its wires, so nothing brings +5V in: the supplies are not judged, the loads of PA0 are
        let sheet = include_str!(
            "../../../test_schematics/sources/logic-1_contradicting_outputs.kicad_sch"
        );
        let sheet = sheet.replace(
            "(at 30.48 35.56 0) (unit 1)",
            "(at 30.48 535.56 0) (unit 1)",
        );
        let found = crate::testing::fingerprints_of(&super::Logic1, &sheet);
        assert_eq!(found, ["LOGIC-1:net /MODE|pin U1.3"], "{found:?}");
    }
}
