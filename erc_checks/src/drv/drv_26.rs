//! `DRV-26` Changeover contact between a supply and ground

use super::drv_gate::volts;
use super::relay_contacts::{Pole, poles, resistor_current};
use crate::losses::{Stated, about, assumed, net_current};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv26;

static META: CheckMeta = CheckMeta {
    id: "DRV-26",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "arc_volts",
            default: 10.0,
            unit: "V",
            doc: "the voltage between the two fixed contacts from which an arc can reach across",
            choices: &[],
        },
        Param {
            name: "arc_amperes",
            default: 0.1,
            unit: "A",
            doc: "the load current from which an arc can reach across at a lower voltage too",
            choices: &[],
        },
    ],
};

/// The rail and the ground that the fixed contacts of one pole are on
struct Throws {
    rail: NetId,
    ground: NetId,
    volts: f64,
}

impl Check for Drv26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The poles of relays and mechanical switches with one fixed contact on a supply and the other on ground, each
    /// straight or behind a fuse or a ferrite, and a load on the moving one. A supply of unknown voltage, and a load
    /// that resistors hold below the current, are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            // The poles of a reversing relay say the same, so they are one finding
            let mut by_supply: BTreeMap<(NetId, NetId), Vec<Arcing>> = BTreeMap::new();
            for pole in poles(cx, part) {
                if let Some(arcing) = arcing(cx, part, pole) {
                    let nets = (arcing.throws.rail, arcing.throws.ground);
                    by_supply.entry(nets).or_default().push(arcing);
                }
            }
            let found = by_supply.into_values();
            out.extend(found.filter_map(|poles| finding(cx, part, &poles)));
        }
        out
    }
}

/// Whether the contacts of a relay that meet at a net are reported here: the arc between them is this check's
pub(super) fn arcs_at(cx: &Ctx, relay: PartId, common: NetId) -> bool {
    poles(cx, relay)
        .into_iter()
        .filter_map(|pole| arcing(cx, relay, pole))
        .any(|arcing| arcing.common == common)
}

/// The supply and the ground that the fixed contacts reach
fn between(cx: &Ctx, throws: &[PinId]) -> Option<Throws> {
    let nets: BTreeSet<NetId> = throws
        .iter()
        .filter_map(|p| cx.board().pin(*p).net)
        .collect();
    let power = cx.power();
    let ends: Vec<NetId> = nets.iter().filter_map(|n| end(cx, *n)).collect();
    let rail = ends.iter().copied().find(|n| !power.is_ground(*n))?;
    let ground = ends.iter().copied().find(|n| power.is_ground(*n))?;
    Some(Throws {
        rail,
        ground,
        volts: volts(cx, rail)?.nominal.abs(),
    })
}

/// The rail or ground at a contact, straight or behind one short, fuse or ferrite. A resistor limits the arc, so it
/// ends the way.
fn end(cx: &Ctx, net: NetId) -> Option<NetId> {
    let power = cx.power();
    let passes =
        |e: &&Edge| matches!(e.element, Element::Short | Element::Fuse | Element::Ferrite);
    if power.is_power_net(net) {
        return Some(net);
    }
    cx.conduction()
        .edges_at(net)
        .filter(passes)
        .map(|e| e.far(net))
        .find(|far| power.is_power_net(*far))
}

/// A pole between a supply and ground whose load is large enough, or not known to be small
struct Arcing {
    common: NetId,
    throws: Throws,
    stated: Option<Stated>,
    source: Provenance,
}

fn arcing(cx: &Ctx, part: PartId, pole: Pole) -> Option<Arcing> {
    let b = cx.board();
    let throws = between(cx, &pole.throws)?;
    let common = b.pin(pole.common).net?;
    let has_load = net_pins(b, common).any(|p| {
        let other = b.pin(p).part;
        other != part && cx.fitted(other)
    });
    if !has_load || cx.power().is_ground(common) {
        return None;
    }
    let stated = net_current(cx, common);
    let drawn = match &stated {
        Some(stated) => Some(stated.amperes),
        // The arc is of the steady current that the contact opens. A capacitor only takes a pulse when it closes
        None => resistor_current(cx, common, throws.volts, &BTreeSet::from([part]), true),
    };
    let is_high = throws.volts >= cx.param(&META, "arc_volts");
    // Below the voltage only a stated current counts, as the resistors give no more than the largest one; above it only
    // a known small one clears the contact
    let arcs = |amperes: f64| amperes >= cx.param(&META, "arc_amperes");
    let counts = if is_high {
        drawn.is_none_or(arcs)
    } else {
        stated.as_ref().is_some_and(|stated| arcs(stated.amperes))
    };
    counts.then_some(Arcing {
        common,
        throws,
        stated,
        source: pole.source,
    })
}

fn finding(cx: &Ctx, part: PartId, poles: &[Arcing]) -> Option<Finding> {
    let b = cx.board();
    let throws = &poles.first()?.throws;
    let commons: BTreeSet<NetId> = poles.iter().map(|p| p.common).collect();
    let names: Vec<&str> = commons.iter().map(|n| b.net(*n).name.as_str()).collect();
    let (rail, ground) = (&b.net(throws.rail).name, &b.net(throws.ground).name);
    let mut finding = cx
        .finding(&META)
        .part(part)
        .nets(commons.iter().copied())
        .related_nets([throws.rail, throws.ground])
        .message(format!(
            "{} switches {} between {rail} ({}) and {ground}: an arc at the opening contact can reach the other one and short {rail} to {ground}",
            b.part(part).designator,
            and_list(&names),
            about(throws.volts, Unit::Volt),
        ))
        .fact(
            "voltage without an arc across",
            format!("below {}", about(cx.param(&META, "arc_volts"), Unit::Volt)),
            assumed(cx, &META, "arc_volts"),
        )
        .input(format!("{rail} voltage"), throws.volts)
        .fix("a resistor in the ground contact, or a contact for the supply and another for ground that closes later");
    for pole in poles {
        let of = format!("contacts at {}", b.net(pole.common).name);
        finding = finding.fact(of, "one pole", pole.source.clone());
        if let Some(stated) = &pole.stated {
            finding = stated.state(cx, finding);
        }
    }
    Some(finding.build())
}

inventory::submit!(Registered(&Drv26));

#[cfg(test)]
mod tests {
    use crate::testing::{Row, netlist};
    use crate::{RunOptions, run_with};

    #[test]
    fn changeover_contacts() {
        // Wrong: K1 (part data) and K2 (EN 50005 numbers) at 24 V, K3 behind a fuse, SW1 a switch, K4 at 5 V with
        // 0.5 A stated, K9 reverses a motor. Right: K5 between two supplies, K6 at 5 V, K7 with a resistor in
        // the ground contact, SW2 for a logic input, K8 with an open contact
        let found = crate::testing::fingerprints(&super::Drv26, "drv-26_changeover_contacts");
        assert_eq!(
            found,
            [
                "DRV-26:net /M1|part K1",
                "DRV-26:net /M2|part K2",
                "DRV-26:net /M3|part K3",
                "DRV-26:net /M4|part K4",
                "DRV-26:net /M5|part SW1",
                "DRV-26:net /M9A|net /M9B|part K9",
            ]
        );
    }

    /// What is found for a switch with its contacts on a supply and ground, with these parts on the moving one (`/OUT`)
    fn switched(supply: &str, parts: &[Row]) -> usize {
        let contacts = [
            ("COM", "passive", "/OUT"),
            ("NO", "passive", supply),
            ("NC", "passive", "GND"),
        ];
        let switch: Row = ("SW1", "Switch:SW_Changeover", "SW_Changeover", &contacts);
        let mut rows = vec![switch];
        rows.extend(parts);
        let report = run_with(&[&super::Drv26], &netlist(&rows), &RunOptions::default()).unwrap();
        report.findings.len()
    }

    #[test]
    fn small_loads_of_a_switch() {
        let pull_down: Row = (
            "R1",
            "Device:R",
            "100k",
            &[("~", "passive", "/OUT"), ("~", "passive", "GND")],
        );
        let gate: Row = (
            "Q1",
            "Transistor_FET:Q_NMOS_GDS",
            "NMOS",
            &[
                ("G", "input", "/OUT"),
                ("D", "passive", "/LOAD"),
                ("S", "passive", "GND"),
            ],
        );
        let motor: Row = (
            "M1",
            "Motor:Motor_DC",
            "Motor",
            &[("+", "passive", "/OUT"), ("-", "passive", "GND")],
        );
        assert_eq!(switched("+12V", &[motor]), 1);
        // The gate of a MOSFET takes no current
        assert_eq!(switched("+12V", &[gate, pull_down]), 0);
        // A filter: 47 Ω at 5 V could pass 0.11 A, but only charges the capacitor
        let series: Row = (
            "R2",
            "Device:R",
            "47",
            &[("~", "passive", "/OUT"), ("~", "passive", "/IN")],
        );
        let capacitor: Row = (
            "C1",
            "Device:C",
            "100n",
            &[("~", "passive", "/IN"), ("~", "passive", "GND")],
        );
        assert_eq!(switched("+5V", &[series, capacitor]), 0);
        assert_eq!(switched("+12V", &[series, capacitor]), 0);
        // The same capacitor straight on the contact, as it debounces a level switch, and beside a motor
        let debounce: Row = (
            "C2",
            "Device:C",
            "100n",
            &[("~", "passive", "/OUT"), ("~", "passive", "GND")],
        );
        assert_eq!(switched("+12V", &[debounce, pull_down]), 0);
        assert_eq!(switched("+12V", &[debounce, motor]), 1);
    }
}
