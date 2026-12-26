//! `DBG-7` No unfitted pull-up or pull-down on an EN pin

use super::named_pins;
use crate::board_facts::{Damage, Fact, FactRules, Follows};
use crate::conn::circuit_protect::graph;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::wire::inverted_output;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::PinFunction;
use erc_analysis::pins::{PinUse, pulled_to};
use erc_analysis::power_states::{ALL_ON, Conducts};
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId};

pub struct Dbg7;

static META: CheckMeta = CheckMeta {
    id: "DBG-7",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::Never("the enable is driven as it is, with or without a place for a pull"),
    follows: &[
        Follows::toned(
            Fact::Study,
            "the few boards of a study are reworked by hand, without a place for the part",
        ),
        Follows::toned(
            Fact::LowLeakageBattery,
            "a pull that is fitted there takes current at rest",
        ),
    ],
};

impl Check for Dbg7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// An enable pin of a fitted IC (`EN`, `ON`, `SHDN` by name) without resistor footprints, fitted or not,
    /// to both a rail and a ground: tied to a rail, driven from one place, or pulled one way only. The `PDR_ON` of an
    /// STM32 turns its power-down reset on, not the part. A pin left open is not reported where a pull inside the part
    /// holds it (USB2514B PRTPWR/BC_EN), by its circuit only while the pull is on with every supply there. An open
    /// enable of a converter that its pull holds off still is. For an inverting buck the ground is its negative output.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_ic() && !cx.classes().get(part).is_programmable() {
                continue;
            }
            let own_ground = inverted_output(cx, part);
            let mut seen = Vec::new();
            for (pin, f) in named_pins(cx, part) {
                let supervisor = b.pin(pin).name.to_uppercase().contains("PDR_ON");
                if f.function != PinFunction::Enable || supervisor || seen.contains(&pin) {
                    continue;
                }
                seen.push(pin);
                let Some(net) = b.pin(pin).net else { continue };
                if power.is_ground(net) || own_ground == Some(net) {
                    continue;
                }
                let mut named_parts = Vec::new();
                let mut named_pins = Vec::new();
                let how = if power.is_rail(net) {
                    format!("tied to {}", b.net(net).name)
                } else {
                    let (up, down) = pulls(cx, net, own_ground);
                    if !up.is_empty() && !down.is_empty() {
                        continue;
                    }
                    let drivers: Vec<_> = net_pins(b, net)
                        .filter(|p| *p != pin && !cx.classes().get(b.pin(*p).part).is_resistor())
                        .collect();
                    match (up.is_empty(), down.is_empty()) {
                        (false, _) => {
                            named_parts.clone_from(&up);
                            format!(
                                "pulled up by {} with no footprint to pull it down",
                                designators(cx, up)
                            )
                        }
                        (_, false) => {
                            named_parts.clone_from(&down);
                            format!(
                                "pulled down by {} with no footprint to pull it up",
                                designators(cx, down)
                            )
                        }
                        // A pin left open on purpose: the part's own internal pull holds it
                        _ if drivers.is_empty() && is_held_inside(cx, pin) => continue,
                        _ if drivers.is_empty() => "left with no pull either way".into(),
                        _ => {
                            named_pins.clone_from(&drivers);
                            format!("driven by {} only", pin_list(cx, &drivers))
                        }
                    }
                };
                out.push(
                    cx.finding(&META)
                        .pin(pin)
                        .net(net)
                        .related_parts(named_parts)
                        .related_pins(named_pins)
                        .message(format!("{} {how}", pin_list(cx, &[pin])))
                        .fix("drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level")
                        .build(),
                );
            }
        }
        out
    }
}

/// Whether a pull inside the part holds an open enable where it should be: at either level, but on for a converter,
/// which never starts with its enable pulled off
fn is_held_inside(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let is_converter = cx.power_tree().of_part(part).next().is_some();
    match cx.pins().what(pin).and_then(PinUse::runs_high) {
        Some(true) if is_converter => is_pulled(cx, pin, PullSide::Up),
        Some(false) if is_converter => is_pulled(cx, pin, PullSide::Down),
        _ => is_pulled(cx, pin, PullSide::Up) || is_pulled(cx, pin, PullSide::Down),
    }
}

/// Whether a pull inside the part may hold a pin at `side` with every supply there: by the circuit of the part, else by
/// its data. Only a pull that is surely off does not count.
fn is_pulled(cx: &Ctx, pin: PinId, side: PullSide) -> bool {
    let states = cx.power_states();
    let all_on = states.states.iter().find(|s| s.name == ALL_ON);
    let by_circuit = all_on.and_then(|state| pulled_to(graph(cx), states, state, pin, side));
    match by_circuit {
        Some(conducts) => conducts != Conducts::No,
        None => {
            let pull = cx.pins().get(pin).and_then(|p| p.pull.as_ref());
            pull.is_some_and(|pull| pull.value.side == side)
        }
    }
}

/// The resistors (fitted or not) from `net` to a rail and to a ground. With `own_ground`, the negative output that an
/// inverting buck has its ground pins on, that net is the low level and the ground of the board a high one.
fn pulls(cx: &Ctx, net: NetId, own_ground: Option<NetId>) -> (Vec<PartId>, Vec<PartId>) {
    let b = cx.board();
    let power = cx.power();
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for pin in net_pins(b, net) {
        let r = b.pin(pin).part;
        if !cx.classes().get(r).is_resistor() || b.part(r).pins.len() != 2 {
            continue;
        }
        let far = b
            .part(r)
            .pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net);
        match far {
            Some(n) if own_ground == Some(n) => down.push(r),
            Some(n) if power.is_rail(n) => up.push(r),
            Some(n) if power.is_ground(n) && own_ground.is_some() => up.push(r),
            Some(n) if power.is_ground(n) => down.push(r),
            _ => {}
        }
    }
    (up, down)
}

inventory::submit!(Registered(&Dbg7));

#[cfg(test)]
mod tests {
    #[test]
    fn enable_without_override() {
        // U1 tied to +5V, U2 pulled up only, U3 driven by a port only. Right: U4 with both resistors, and the inverting
        // bucks U6 (EN on its own ground, -12V) and U7 (a resistor to +5V and one to its own ground, -15V)
        let found = crate::testing::fingerprints(&super::Dbg7, "dbg-7_enable_pulls");
        assert_eq!(
            found,
            [
                "DBG-7:net +5V|pin U1.4",
                "DBG-7:net /EN_U2|pin U2.4",
                "DBG-7:net /EN_U3|pin U3.4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn supervisor_switch_is_no_enable() {
        // Right: U1's PDR_ON behind R1; U2's EN is tied to the rail
        assert_eq!(
            crate::testing::fingerprints(&super::Dbg7, "dbg-7_supervisor_switch"),
            ["DBG-7:net +3V3|pin U2.3"]
        );
    }

    /// USB2514B PRTPWR/BC_EN left open is the part's internal pull-down: no finding. The same pin name on an
    /// unknown hub, and a known pin with a connector on it, still fire.
    #[test]
    fn internal_pull_down_holds_open_pin() {
        let found = crate::testing::fingerprints(&super::Dbg7, "dbg-7_internal_pull");
        assert_eq!(
            found,
            [
                "DBG-7:net /PWR2_U1|pin U1.2",
                "DBG-7:net unconnected-(U2-PRTPWR1{slash}BC_EN1-Pad1)|pin U2.1",
                "DBG-7:net unconnected-(U2-PRTPWR2{slash}BC_EN2-Pad2)|pin U2.2",
            ],
            "{found:?}"
        );
    }
    /// What DBG-7 finds on U1, an own part whose EN is open; `pins` and `rest` are more of its part file
    fn with_open_enable(class: &str, pins: &str, rest: &str) -> Vec<String> {
        const P: &str = "passive";
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:Conn",
                "Conn_01x02",
                &[("1", P, "+5V"), ("2", P, "GND")],
            ),
            (
                "U1",
                "Test:OWN1",
                "OWN1",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("OUT", "power_out", "+3V3"),
                    ("EN", "input", "unconnected-(U1-EN-Pad3)"),
                    ("MODE", "input", "GND"),
                    ("GND", "power_in", "GND"),
                ],
            ),
        ]);
        let file = format!(
            "[docs]\nD = \"Test part, Rev. A\"\n[[part]]\nname = \"OWN1\"\nmatch = [\"OWN1*\"]\nclass = \"{class}\"\n\
             [[part.pin]]\nnames = [\"VIN\", \"OUT\", \"MODE\", \"GND\"]\ndoc = \"D p. 1\"\n\
             [[part.pin]]\nnames = [\"EN\"]\nsupply = \"VIN\"\ndoc = \"D p. 1\"\n{pins}{rest}"
        );
        let mut opts = crate::RunOptions::default();
        opts.config.part_files = [("own.toml".to_owned(), file)].into_iter().collect();
        let report = crate::run_with(&[&super::Dbg7], &design, &opts).unwrap();
        let found = report.findings.iter().chain(&report.candidates);
        found.map(|f| f.fingerprint_names().to_owned()).collect()
    }

    const OPEN: &str = "DBG-7:net unconnected-(U1-EN-Pad3)|pin U1.3";

    /// Part data holds an open enable as the hub's does, but a converter that its own pull keeps off never starts
    #[test]
    fn a_pull_of_the_part_data_holds_an_open_enable() {
        let pull = |side: &str| format!("pull = {{ side = \"{side}\", doc = \"D p. 2\" }}\n");
        assert_eq!(with_open_enable("load switch", "", ""), [OPEN]);
        let up = with_open_enable("load switch", &pull("up"), "");
        assert_eq!(up, Vec::<String>::new());
        assert_eq!(with_open_enable("load switch", &pull("down"), ""), [OPEN]);
        let other = with_open_enable("analog switch", &pull("down"), "");
        assert_eq!(other, Vec::<String>::new());
    }

    /// The pull-up of a circuit counts while it is on: MODE is at ground, so one that needs it high is off
    #[test]
    fn a_pull_of_a_circuit_holds_an_open_enable_while_it_is_on() {
        let circuit = |on: &str| {
            format!(
                "[part.circuit]\n[[part.circuit.resistor]]\nbetween = [\"EN\", \"VIN\"]\n\
                 ohms = {{ typ = 100e3, doc = \"D p. 3\" }}\non = {{ {on} }}\ndoc = \"D p. 3\"\n"
            )
        };
        let found = |on: &str| with_open_enable("load switch", "", &circuit(on));
        assert_eq!(found("low = [\"MODE\"]"), Vec::<String>::new());
        assert_eq!(found("high = [\"MODE\"]"), [OPEN]);
    }
}
