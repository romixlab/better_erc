//! `WIRE-14` Ground-named pin on a net that is not a ground

use crate::gnd::isolation::{Isolation, circuit_grounds, named_sides};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_parts, part_nets};
use erc_analysis::power::{GroundKind, NameRole, PowerSignal, read_name};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Wire14;

static META: CheckMeta = CheckMeta {
    id: "WIRE-14",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Wire14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per net, the pins named as a ground (`GND`, `VSS`, `AGND`, `PGND`; chassis and earth pins left out, a shield
    /// goes to ground through an RC on purpose) on a net that is no ground of the power structure, or a ground only
    /// because of such pins (no name, power symbol or project file says so). Quiet are the ground pins of an
    /// inverting buck on its negative output ([`inverted_output`]) and an isolated ground ([`isolated_ground`]).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut stray: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for p in cx.components() {
            for q in &b.part(p).pins {
                let Some(net) = b.pin(*q).net else { continue };
                let quiet = b.net(net).kind == NetKind::Unconnected
                    || !ground_pin(cx, *q)
                    || named_ground(cx, net)
                    || inverted_output(cx, p) == Some(net);
                if !quiet {
                    stray.entry(net).or_default().push(*q);
                }
            }
        }
        if stray.is_empty() {
            return Vec::new();
        }
        let isolation = Isolation::of(cx);
        stray
            .into_iter()
            .filter(|(net, _)| !isolated_ground(cx, &isolation, *net))
            .map(|(net, pins)| finding(cx, net, pins))
            .collect()
    }
}

/// Whether a pin's name says it is a ground of the circuit
fn ground_pin(cx: &Ctx, pin: PinId) -> bool {
    match read_name(&cx.board().pin(pin).name, false).role {
        NameRole::Ground(kind) => !matches!(kind, GroundKind::Chassis | GroundKind::Earth),
        _ => false,
    }
}

/// Whether more than ground pins make a net a ground: its name, a power symbol or the project file
fn named_ground(cx: &Ctx, net: NetId) -> bool {
    let ground = cx.power().grounds.get(&net);
    ground.is_some_and(|g| g.signals.iter().any(|s| s.value != PowerSignal::GroundPin))
}

/// Whether a net that only ground pins name is the ground behind an isolation barrier: a barrier keeps it apart from
/// a named ground, and two parts say that it is one, by a ground pin or as an isolator with a side on it. One part
/// alone can be the miswired one. A transformer does not count: its winding is on the switching node too.
fn isolated_ground(cx: &Ctx, isolation: &Isolation, net: NetId) -> bool {
    let (b, power) = (cx.board(), cx.power());
    if !power.is_ground(net) {
        return false;
    }
    let mut parts: BTreeSet<PartId> = BTreeSet::new();
    let mut barriers = 0;
    for part in net_parts(b, &[net]).into_iter().filter(|p| cx.fitted(*p)) {
        let sides = named_sides(cx, part).map(|s| s.map(|pins| circuit_grounds(cx, &pins)));
        let divides = sides.is_some_and(|[first, second]| {
            let far = |own: &BTreeSet<NetId>, other: &BTreeSet<NetId>| {
                own.contains(&net)
                    && !other.contains(&net)
                    && other.iter().any(|g| named_ground(cx, *g))
            };
            far(&first, &second) || far(&second, &first)
        });
        barriers += usize::from(divides);
        let mut pins = b.part(part).pins.iter().copied();
        let says = pins.any(|q| b.pin(q).net == Some(net) && ground_pin(cx, q));
        if divides || says || cx.classes().get(part) == PartClass::Isolator {
            parts.insert(part);
        }
    }
    let kept_apart = || {
        let own = isolation.domain(net);
        let mut named = power.grounds.keys().filter(|g| named_ground(cx, **g));
        named.any(|g| {
            let far = isolation.domain(*g);
            matches!((own, far), (Some(a), Some(b)) if isolation.apart(a, b))
        })
    };
    parts.len() > 1 && (barriers > 0 || kept_apart())
}

/// The finding on the ground pins of one net
fn finding(cx: &Ctx, net: NetId, pins: Vec<PinId>) -> Finding {
    let (b, power) = (cx.board(), cx.power());
    let what = if power.is_rail(net) {
        "a rail"
    } else if power.is_ground(net) {
        "a ground only by its ground pins, joined to no named ground"
    } else {
        "not a ground"
    };
    let are = if pins.len() == 1 { "is" } else { "are" };
    let parts: BTreeSet<PartId> = pins.iter().map(|q| b.pin(*q).part).collect();
    cx.finding(&META)
        .message(format!(
            "{} {are} on {}, which is {what}",
            pin_list(cx, &pins),
            b.net(net).name
        ))
        .pins(pins)
        .parts(parts)
        .net(net)
        .fix("correct the symbol or the wiring; declare an isolated ground as a ground; waive a real negative supply")
        .build()
}

/// The output of a buck converter wired as an inverting one, which its own ground pins are on: its inductor goes
/// from the switching node to ground, and the output is not above ground
pub(crate) fn inverted_output(cx: &Ctx, part: PartId) -> Option<NetId> {
    let power = cx.power();
    cx.power_tree().of_part(part).find_map(|c| {
        let net = c.output?;
        let node = c.switch_node?;
        // The supply graph has no links to ground
        let to_ground = net_parts(cx.board(), &[node])
            .into_iter()
            .filter(|p| cx.fitted(*p) && cx.classes().get(*p) == PartClass::Inductor)
            .flat_map(|p| part_nets(cx.board(), p))
            .any(|far| far != net && power.is_ground(far));
        let inverts =
            to_ground && c.power_input != Some(net) && power.volts(net).is_none_or(|v| v <= 0.0);
        inverts.then_some(net)
    })
}

inventory::submit!(Registered(&Wire14));

#[cfg(test)]
mod tests {
    #[test]
    fn ground_pins_off_ground() {
        // Wrong: the ground pin of the boost converter U1 on its switching node. Right: U2 on ground, the shield of
        // J1, and U3, a buck that makes -12 V with its inductor to ground.
        assert_eq!(
            crate::testing::fingerprints(&super::Wire14, "wire-14_ground_pin_not_ground"),
            ["WIRE-14:net /SW|part U1|pin U1.2"]
        );
    }

    /// The isolated converters schematic with the ground of an isolator's second side renamed to `SIDE`, and with
    /// `joined` the output return of a converter, which then names its pin `0V`, on the same net
    fn isolated(joined: bool) -> Vec<String> {
        let sheet =
            include_str!("../../../test_schematics/sources/gnd-2_isolated_converters.kicad_sch");
        let mut sheet = sheet.replace("\"GND_E\"", "\"SIDE\"");
        if joined {
            sheet = sheet
                .replace("\"GND_A\"", "\"SIDE\"")
                .replace("\"-VOUT\"", "\"0V\"");
        }
        crate::testing::fingerprints_of(&super::Wire14, &sheet)
    }

    #[test]
    fn a_ground_behind_a_barrier_needs_no_name() {
        assert_eq!(isolated(true), [""; 0]);
    }

    #[test]
    fn one_isolator_alone_makes_no_ground() {
        assert_eq!(isolated(false), ["WIRE-14:net /SIDE|part U5|pin U5.4"]);
    }

    #[test]
    fn a_net_is_reported_once_with_its_pins() {
        let sheet = include_str!(
            "../../../test_schematics/sources/wire-14_ground_pin_not_ground.kicad_sch"
        );
        // Renames the input of the inverting buck U3 too, which then no longer reads as one
        let sheet = sheet.replace("(name \"VIN\"", "(name \"GND\"");
        let found = crate::testing::fingerprints_of(&super::Wire14, &sheet);
        assert_eq!(
            found,
            [
                "WIRE-14:net +5V|part U1|part U2|part U3|pin U1.3|pin U2.3|pin U3.1",
                "WIRE-14:net -12V|part U3|pin U3.2",
                "WIRE-14:net /SW|part U1|pin U1.2",
            ]
        );
    }
}
