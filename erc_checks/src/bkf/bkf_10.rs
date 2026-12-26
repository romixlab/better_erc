//! `BKF-10` Level shifter pull-ups feed an unpowered target

use crate::conn::circuit_protect::graph;
use crate::io::io_levels::control;
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::When;
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, circuit_pulls};
use erc_analysis::power_states::Conducts;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf10;

static META: CheckMeta = CheckMeta {
    id: "BKF-10",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "supply_ohms_max",
        default: 10.0,
        unit: "ohm",
        doc: "the largest resistor between a rail and a connector contact that still makes it a supply contact",
        choices: &[],
    }],
};

/// Most series parts between a translator and the connector
const SERIES_MAX: usize = 2;

/// A pull-up inside a part that is there from power-up, without firmware
struct PullUp {
    rail: NetId,
    /// The pins at the level that joins it; empty where nothing takes it off
    enables: BTreeSet<PinId>,
    /// What says that it is there
    doc: String,
    source: Provenance,
}

/// The lines of a translator on one rail that leave through one connector: the translator's pins, the connector's
struct Lines {
    pins: BTreeSet<PinId>,
    contacts: BTreeSet<PinId>,
    /// Those of all the pins
    enables: BTreeSet<PinId>,
    /// Of the first pin
    doc: String,
    source: Provenance,
}

impl Check for Bkf10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The translators whose circuit or part data gives their lines internal pull-ups that are there from power-up:
    /// the lines on a rail of this board that go to a connector which carries no supply, so that what is plugged in
    /// has one of its own and may be off. Where the circuit says when a pull-up is there, that decides; else the
    /// output enables of the part do.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_translator() {
                continue;
            }
            for ((rail, connector), lines) in &lines(cx, part) {
                if !carries_supply(cx, *connector, &lines.contacts) {
                    out.push(finding(cx, part, *rail, *connector, lines));
                }
            }
        }
        out
    }
}

/// The pulled-up lines of a translator by the rail they are pulled to and the connector they reach
fn lines(cx: &Ctx, part: PartId) -> BTreeMap<(NetId, PartId), Lines> {
    let b = cx.board();
    let mut out: BTreeMap<(NetId, PartId), Lines> = BTreeMap::new();
    let by_names = on_by_default(cx, part);
    for pin in &b.part(part).pins {
        let line = matches!(cx.pins().what(*pin), None | Some(PinUse::Data));
        let Some(net) = b.pin(*pin).net.filter(|_| line) else {
            continue;
        };
        let Some(pull) = pull_up(cx, *pin, by_names.as_ref()) else {
            continue;
        };
        for contact in reached(cx, net, Mode::Dc, SERIES_MAX)
            .into_iter()
            .flat_map(|n| net_pins(b, n))
        {
            let connector = b.pin(contact).part;
            if cx.fitted(connector) && cx.classes().get(connector).is_connector() {
                let lines = out.entry((pull.rail, connector)).or_insert_with(|| Lines {
                    pins: BTreeSet::new(),
                    contacts: BTreeSet::new(),
                    enables: BTreeSet::new(),
                    doc: pull.doc.clone(),
                    source: pull.source.clone(),
                });
                lines.pins.insert(*pin);
                lines.contacts.insert(contact);
                lines.enables.extend(&pull.enables);
            }
        }
    }
    out
}

/// The pull-up to a rail that a pin has from power-up: by the circuit of its part, else by the pin model while the
/// outputs of the part are on. `by_names` are the output enables that keep them on, `None` when something else decides.
fn pull_up(cx: &Ctx, pin: PinId, by_names: Option<&BTreeSet<PinId>>) -> Option<PullUp> {
    let model = cx.pins().get(pin);
    let stated = model
        .and_then(|m| m.pull.as_ref())
        .filter(|p| p.value.side == PullSide::Up);
    let mut own = circuit_pulls(cx.board(), cx.power(), cx.conduction(), pin);
    own.retain(|p| p.side == PullSide::Up);
    if own.is_empty() {
        let stated = stated?;
        return Some(PullUp {
            rail: model?.supply.as_ref()?.value,
            enables: by_names?.clone(),
            doc: stated.value.doc.clone(),
            source: stated.source.clone(),
        })
        .filter(|pull| cx.power().is_rail(pull.rail));
    }
    own.into_iter()
        .filter(|p| cx.power().is_rail(p.to))
        .find_map(|p| {
            let mut enables = BTreeSet::new();
            let enables = match met(cx, &p.inner.when, &mut enables) {
                Some(true) => enables,
                Some(false) => return None,
                // The circuit does not say what decides: the output enables by their names do
                None => by_names
                    .filter(|_| p.inner.when.not_known().is_some())?
                    .clone(),
            };
            let (doc, source) = match stated {
                Some(s) => (s.value.doc.clone(), s.source.clone()),
                None => (p.inner.names(), p.inner.source()),
            };
            Some(PullUp {
                rail: p.to,
                enables,
                doc,
                source,
            })
        })
}

/// Whether the condition of a pull-up is met from power-up, with the pins whose level does it put into `enables`;
/// `None` when firmware or something unknown decides
fn met(cx: &Ctx, when: &When, enables: &mut BTreeSet<PinId>) -> Option<bool> {
    let states = cx.power_states();
    // Without a source nobody knows which rail is off
    let resting = states.resting().filter(|_| !states.sources.is_empty());
    let holds = || resting.map(|state| states.holds(graph(cx), when, state));
    let is_supplied = |pin: PinId| {
        let net = cx.board().pin(pin).net?;
        let is_off = states.has_origin(net) && resting.is_some_and(|s| s.is_off(net));
        Some(!is_off)
    };
    match when {
        When::Always => Some(true),
        When::High(pin) | When::Low(pin) => {
            if holds() == Some(Conducts::No) {
                return Some(false);
            }
            let net = cx.board().pin(*pin).net?;
            let is_met = level(cx, net, *pin)? == matches!(when, When::High(_));
            if is_met {
                enables.insert(*pin);
            }
            Some(is_met)
        }
        When::Powered(pin) => is_supplied(*pin),
        When::Unpowered(pin) => is_supplied(*pin).map(|on| !on),
        When::Joined(_) => match holds()? {
            Conducts::Yes => Some(true),
            Conducts::No => Some(false),
            Conducts::NotKnown(_) => None,
        },
        When::All(terms) => of_terms(cx, terms, false, enables),
        When::Any(terms) => of_terms(cx, terms, true, enables),
        When::NotKnown(_) => None,
    }
}

/// [`met`] for a list, where one term that is `decisive` decides: a false one of an "and", a true one of an "or"
fn of_terms(
    cx: &Ctx,
    terms: &[When],
    decisive: bool,
    enables: &mut BTreeSet<PinId>,
) -> Option<bool> {
    let met: Vec<Option<bool>> = terms.iter().map(|t| met(cx, t, enables)).collect();
    if met.contains(&Some(decisive)) {
        return Some(decisive);
    }
    (!met.contains(&None)).then_some(!decisive)
}

/// The output enables of a part, when each has its active level from power-up; `None` when firmware or something
/// unknown decides
fn on_by_default(cx: &Ctx, part: PartId) -> Option<BTreeSet<PinId>> {
    let b = cx.board();
    let enables = output_enables(cx, part);
    let on = enables.iter().all(|pin| {
        let active = cx.pins().what(*pin).and_then(PinUse::runs_high);
        let level = b.pin(*pin).net.and_then(|net| level(cx, net, *pin));
        level.is_some() && level == active
    });
    on.then_some(enables)
}

fn output_enables(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    let is_one = |what: PinUse| what.is_enable() || matches!(what, PinUse::OutputEnable { .. });
    cx.pins().of_part(cx.view(), part, is_one).collect()
}

/// The level of a net that a rail, a ground or a pull gives it (`true` for high)
fn level(cx: &Ctx, net: NetId, reader: PinId) -> Option<bool> {
    if cx.power().is_power_net(net) {
        return Some(cx.power().is_rail(net));
    }
    let control = control(cx, net, &[reader]);
    (!control.held && control.up != control.down).then_some(control.up)
}

/// Whether a contact of the connector other than `lines` is on a rail, or on a net that a rail feeds or that feeds
/// one: through a fuse, a ferrite, a jumper or a switch
pub(crate) fn carries_supply(cx: &Ctx, connector: PartId, lines: &BTreeSet<PinId>) -> bool {
    let b = cx.board();
    let power = cx.power();
    let graph = cx.conduction();
    let ohms_max = cx.param(&META, "supply_ohms_max");
    let nets: BTreeSet<NetId> = b
        .part(connector)
        .pins
        .iter()
        .filter(|pin| !lines.contains(*pin))
        .filter_map(|pin| b.pin(*pin).net)
        .collect();
    nets.into_iter().any(|net| {
        power.is_rail(net)
            || !power.is_ground(net)
                && graph
                    .reach(power, net, Mode::Logic, Limits::default())
                    .iter()
                    .any(|path| {
                        let supplies = path.edges.iter().all(|i| match graph.edges[*i].element {
                            Element::Resistor(ohms) => ohms.is_some_and(|r| r <= ohms_max),
                            Element::Inductor
                            | Element::Ferrite
                            | Element::Short
                            | Element::Fuse
                            | Element::Switch
                            | Element::Transistor { .. } => true,
                            _ => false,
                        });
                        supplies && power.is_rail(path.end)
                    })
    })
}

fn finding(cx: &Ctx, part: PartId, rail: NetId, connector: PartId, lines: &Lines) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = lines.pins.iter().copied().collect();
    let who = designators(cx, [part]);
    let enables: Vec<PinId> = lines.enables.iter().copied().collect();
    let enabled = if output_enables(cx, part).is_empty() {
        "it has no output enable".to_owned()
    } else if enables.is_empty() {
        "its output enable does not take them off".to_owned()
    } else {
        let nets: BTreeSet<&str> = enables
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .map(|n| b.net(n).name.as_str())
            .collect();
        let nets: Vec<&str> = nets.into_iter().collect();
        format!(
            "{} on {} turns its outputs on from power-up",
            pin_list(cx, &enables),
            and_list(&nets)
        )
    };
    cx.finding(&META)
        .parts([part, connector])
        .related_nets([rail])
        .related_pins(pins.iter().copied())
        .related_pins(enables.iter().copied())
        .related_nets(enables.iter().filter_map(|p| b.pin(*p).net))
        .message(format!(
            "{who} pulls {} up to {} inside, and {} takes them off the board without a supply: a device there that is off is fed through its signal pins ({enabled})",
            pin_list(cx, &pins),
            b.net(rail).name,
            designators(cx, [connector]),
        ))
        .fact(format!("{who} pull-ups"), &lines.doc, lines.source.clone())
        .fact(
            format!("supply behind {}", b.part(connector).designator),
            "its own",
            Provenance::Assumed {
                rule: "a device on a connector without a supply contact has a supply of its own"
                    .into(),
            },
        )
        .input("rail", &b.net(rail).name)
        .fix("the output enable held off until the device behind the connector has its supply, or a translator without internal pull-ups whose pins stand a voltage without supply")
        .build()
}

inventory::submit!(Registered(&Bkf10));

#[cfg(test)]
mod tests {
    use crate::Finding;
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;

    /// A translator whose line goes to a connector without a supply contact, with its pull-up joined on this condition
    /// and the output enable on this net
    fn pulled(on: &str, enable: &str) -> Vec<Finding> {
        let rows: [Row; 3] = [
            port!("J1", "+3V3"),
            two!(
                "J2",
                "Connector_Generic:Conn_01x02",
                "Conn_01x02",
                "/B",
                "GND"
            ),
            (
                "U1",
                "Logic_LevelTranslator:OWN1",
                "OWN1",
                &[
                    ("VCC", "power_in", "+3V3"),
                    ("B", "bidirectional", "/B"),
                    ("OE", "input", enable),
                    ("GND", "power_in", "GND"),
                ],
            ),
        ];
        let circuit = format!(
            "[[part.circuit.resistor]]\nbetween = [\"B\", \"VCC\"]\nohms = {{ typ = 10e3 }}\n{on}\ndoc = \"D p. 2\"\n"
        );
        let file = own(
            &["VCC", "B", "OE", "GND"],
            "class = \"translator\"",
            &circuit,
        );
        found(&super::Bkf10, &rows, "", &file)
    }

    #[test]
    fn a_pull_up_counts_only_while_its_circuit_joins_it() {
        // Joined while OE is low, whatever the name of the pin says of the outputs
        let low = "on = { low = [\"OE\"] }";
        let joined = one(pulled(low, "GND"));
        assert_eq!(joined.fingerprint_names(), "BKF-10:part J2|part U1");
        assert!(joined.message.contains("(OE) on GND"), "{}", joined.message);
        assert_eq!(pulled(low, "+3V3"), []);
        // Joined while OE is high
        let high = "on = { high = [\"OE\"] }";
        one(pulled(high, "+3V3"));
        assert_eq!(pulled(high, "GND"), []);
        // Nothing takes it off
        let always = one(pulled("", "GND"));
        assert!(
            always.message.contains("does not take them off"),
            "{}",
            always.message
        );
    }

    #[test]
    fn pull_ups_into_a_connector() {
        // U2 (output enable tied high) and U3 (pulled high) to connectors with signals and ground. Right: U4
        // (enable pulled low, a GPIO turns it on), U5 (its connector carries the rail of that side), U6 (the
        // connector's supply arrives through a ferrite), U7 (no internal pull-ups)
        let found = crate::testing::fingerprints(&super::Bkf10, "bkf-10_translator_pull_ups");
        assert_eq!(
            found,
            ["BKF-10:part J2|part U2", "BKF-10:part J3|part U3"],
            "{found:?}"
        );
    }
}
