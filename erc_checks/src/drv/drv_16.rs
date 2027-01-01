//! `DRV-16` Gate driver bootstrap diode or capacitor missing

use super::drv_driver::{Bootstrap, GateDriver, gate_drivers};
use super::drv_gate::volts;
use super::{designators, main_terminals};
use crate::losses::{assumed, datasheet};
use crate::meta::*;
use crate::required::joined;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::BootstrapDiode;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::BTreeSet;

pub struct Drv16;

static META: CheckMeta = CheckMeta {
    id: "DRV-16",
    category: "DRV",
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
    params: &[Param {
        name: "max_recovery",
        default: 100.0,
        unit: "ns",
        doc: "the longest reverse recovery time of a bootstrap diode on the board",
        choices: &[],
    }],
};

impl Check for Drv16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each high side of a gate driver that drives a transistor: a capacitor from its bootstrap pin to its switch
    /// pin, and a diode into the bootstrap pin where the datasheet asks for one on the board. A diode
    /// that is there stands the voltage of the bridge and recovers fast.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drivers(cx)
            .iter()
            .flat_map(|driver| {
                driver
                    .bootstraps
                    .iter()
                    .filter_map(|bootstrap| judge(cx, driver, bootstrap))
            })
            .collect()
    }
}

/// The net of a pin with those joined to it through resistors, other rails and grounds left out
fn around(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    joined(cx, [net], true)
        .into_iter()
        .filter(|n| *n == net || !cx.power().is_power_net(*n))
        .collect()
}

fn judge(cx: &Ctx, driver: &GateDriver, bootstrap: &Bootstrap) -> Option<Finding> {
    let b = cx.board();
    let supply_net = b.pin(bootstrap.supply).net?;
    let switch_net = b.pin(bootstrap.switch).net?;
    let power = cx.power();
    if power.is_ground(supply_net) || power.is_ground(switch_net) {
        return None;
    }
    let own = around(cx, supply_net);
    let switch = around(cx, switch_net);
    if !own.is_disjoint(&switch) || !drives_high_side(cx, &switch) || !plain(cx, driver.part, &own)
    {
        return None;
    }
    let edges: Vec<&Edge> = own
        .iter()
        .flat_map(|n| cx.conduction().edges_at(*n))
        .collect();
    let has_capacitor = edges.iter().any(|e| {
        matches!(e.element, Element::Capacitor(_))
            && (own.contains(&e.a) && switch.contains(&e.b)
                || own.contains(&e.b) && switch.contains(&e.a))
    });
    let diode = |e: &Edge| matches!(e.element, Element::Diode | Element::Zener);
    let feeds = edges
        .iter()
        .any(|e| diode(e) && own.contains(&e.b) && !own.contains(&e.a) && !switch.contains(&e.a));
    let needs_diode = bootstrap.diode == Some(BootstrapDiode::External);
    let has_diode = feeds || !needs_diode;
    if has_capacitor && has_diode {
        return edges
            .iter()
            .filter(|e| {
                diode(e) && own.contains(&e.b) && !own.contains(&e.a) && !switch.contains(&e.a)
            })
            .find_map(|e| unfit_diode(cx, driver, bootstrap, e.part, &switch));
    }
    let reversed: BTreeSet<PartId> = edges
        .iter()
        .filter(|e| {
            !has_diode
                && diode(e)
                && own.contains(&e.a)
                && !own.contains(&e.b)
                && !switch.contains(&e.b)
        })
        .map(|e| e.part)
        .collect();
    let mut missing = Vec::new();
    if !has_capacitor {
        missing.push(format!(
            "no capacitor to {}",
            pin_list(cx, &[bootstrap.switch])
        ));
    }
    if !has_diode && reversed.is_empty() {
        missing.push("no diode from the driver's supply".to_owned());
    } else if !has_diode {
        let names = designators(cx, reversed.iter().copied());
        missing.push(format!("only the reversed diode {names} to charge it"));
    }
    let f = cx
        .finding(&META)
        .pin(bootstrap.supply)
        .related_pins([bootstrap.switch])
        .related_parts(reversed)
        .message(format!(
            "bootstrap pin {} has {}: the high side has no supply to turn its transistor on with",
            pin_list(cx, &[bootstrap.supply]),
            missing.join(" and ")
        ));
    let mut f = driver.fact(cx, f);
    if let Some(doc) = &bootstrap.doc {
        let place = if needs_diode {
            "on the board"
        } else {
            "in the driver"
        };
        f = f.input("bootstrap diode", format!("{place} ({doc})"));
    }
    let fix = match (has_capacitor, has_diode) {
        (false, true) => {
            "a capacitor from the bootstrap pin to the switch pin, close to the driver"
        }
        (true, _) => {
            "a fast diode from the driver's supply to the bootstrap pin, its cathode at the pin"
        }
        (false, false) => {
            "a capacitor from the bootstrap pin to the switch pin, and a fast diode from the driver's supply to the bootstrap pin"
        }
    };
    Some(f.fix(fix).build())
}

/// A bootstrap diode that does not fit. While the high side is on, the bootstrap pin is above the supply of the bridge
/// by the driver's own supply, so the diode blocks the voltage of the bridge. A slow one lets the capacitor discharge
/// into the driver's supply at each edge.
fn unfit_diode(
    cx: &Ctx,
    driver: &GateDriver,
    bootstrap: &Bootstrap,
    diode: PartId,
    switch: &BTreeSet<NetId>,
) -> Option<Finding> {
    let figures = &cx.part_data().get(diode)?.data.figures;
    let name = &cx.board().part(diode).designator;
    let pin = pin_list(cx, &[bootstrap.supply]);
    let start = || {
        let finding = cx
            .finding(&META)
            .pin(bootstrap.supply)
            .related_pins([bootstrap.switch])
            .related_parts([diode]);
        driver.fact(cx, finding)
    };
    let bridge = bridge_supply(cx, switch);
    if let (Some(figure), Some((rail, volts))) = (figures.get("reverse_voltage_max"), bridge)
        && let Some(rated) = figure.max.filter(|rated| volts > *rated)
    {
        let rail_name = &cx.board().net(rail).name;
        let (blocks, rated) = (format_si(volts, Unit::Volt), format_si(rated, Unit::Volt));
        return Some(
            start()
                .related_nets([rail])
                .message(format!(
                    "the bootstrap diode {name} at {pin} blocks the {blocks} of {rail_name} while the high side is on, above its rating of {rated}"
                ))
                .fact(
                    format!("{name} reverse voltage"),
                    format!("{rated} ({})", figure.doc),
                    datasheet(figure),
                )
                .input(format!("{rail_name} voltage"), blocks)
                .input(format!("{name} reverse voltage"), rated)
                .fix("a fast diode rated well above the supply of the bridge")
                .build(),
        );
    }
    let figure = figures.get("reverse_recovery")?;
    let nanoseconds = figure.max.or(figure.typ)? * 1e9;
    let most = cx.param(&META, "max_recovery");
    (nanoseconds > most).then(|| {
        let recovery = format!("{} ns", nanoseconds.round());
        start()
            .severity(Severity::Warning)
            .message(format!(
                "the bootstrap diode {name} at {pin} takes {recovery} to recover: at each edge it discharges the bootstrap capacitor into the driver's supply"
            ))
            .fact(
                format!("{name} reverse recovery time"),
                format!("{recovery} ({})", figure.doc),
                datasheet(figure),
            )
            .fact(
                "longest recovery time",
                format!("{most} ns"),
                assumed(cx, &META, "max_recovery"),
            )
            .input(format!("{name} reverse recovery time"), recovery)
            .fix("a fast or Schottky diode")
            .build()
    })
}

/// The highest supply with a known voltage that a transistor joins to the switch pin's nets
fn bridge_supply(cx: &Ctx, switch: &BTreeSet<NetId>) -> Option<(NetId, f64)> {
    let b = cx.board();
    switch
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_transistor())
        .filter_map(|part| {
            let (drain, source) = main_terminals(cx, part)?;
            (switch.contains(&source) && cx.power().is_rail(drain)).then_some(drain)
        })
        .filter_map(|rail| Some((rail, volts(cx, rail)?.max)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Whether the source of a transistor is on the switch pin's nets; a high side left unused needs no supply
fn drives_high_side(cx: &Ctx, switch: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    switch.iter().flat_map(|n| net_pins(b, *n)).any(|p| {
        cx.classes().get(b.pin(p).part).is_transistor()
            && matches!(cx.pins().what(p), Some(PinUse::Source | PinUse::Emitter))
    })
}

/// Whether nothing on the nets could supply the high side another way: a connector, a converter or a transistor
/// could. A diode without a direction could be the bootstrap diode.
fn plain(cx: &Ctx, driver: PartId, own: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    let known = |part: PartId| {
        own.iter()
            .flat_map(|n| cx.conduction().edges_at(*n))
            .any(|e| e.part == part)
    };
    own.iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .filter(|part| *part != driver && cx.fitted(*part))
        .all(|part| match cx.classes().get(part) {
            PartClass::Resistor
            | PartClass::Capacitor { .. }
            | PartClass::FerriteBead
            | PartClass::NetTie
            | PartClass::Jumper
            | PartClass::TestPoint => true,
            PartClass::Diode { .. } => known(part),
            _ => false,
        })
}

inventory::submit!(Registered(&Drv16));

#[cfg(test)]
mod tests {
    #[test]
    fn bootstrap_parts() {
        // U1 without a capacitor, U2 without its external diode, U3 with the diode reversed, U4 without both, U7, U9,
        // U10 and U12 (by their pin names) without a capacitor. Right: U5 with both, U6 with the diode inside, U8 with
        // an unused high side, U11 (by its pin names) with a capacitor
        let found = crate::testing::fingerprints(&super::Drv16, "drv-16_bootstrap");
        assert_eq!(
            found,
            [
                "DRV-16:pin U1.8",
                "DRV-16:pin U10.8",
                "DRV-16:pin U12.8",
                "DRV-16:pin U2.8",
                "DRV-16:pin U3.8",
                "DRV-16:pin U4.8",
                "DRV-16:pin U7.8",
                "DRV-16:pin U9.8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn diodes_that_do_not_fit() {
        // At 48 V: U1 a diode for 30 V, U2 one that takes 1.8 µs to recover. Right: U3 a fast one for 200 V
        let found = crate::testing::fingerprints(&super::Drv16, "drv-16_bootstrap_diodes");
        assert_eq!(found, ["DRV-16:pin U1.8", "DRV-16:pin U2.8"], "{found:?}");
    }

    #[test]
    fn capacitors_without_part_data() {
        // The sheet with drivers that no part data covers: the capacitor is judged by their pin names, the diode not
        let sheet = include_str!("../../../test_schematics/sources/drv-16_bootstrap.kicad_sch")
            .replace("LM5109B", "HALF_BRIDGE_A")
            .replace("UCC27211A", "HALF_BRIDGE_B");
        let found = crate::testing::fingerprints_of(&super::Drv16, &sheet);
        assert_eq!(
            found,
            [
                "DRV-16:pin U1.8",
                "DRV-16:pin U10.8",
                "DRV-16:pin U12.8",
                "DRV-16:pin U4.8",
                "DRV-16:pin U7.8",
                "DRV-16:pin U9.8"
            ],
            "{found:?}"
        );
    }
}
