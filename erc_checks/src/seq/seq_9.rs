//! `SEQ-9` Rail not discharged at power-off for a part that needs it

use crate::conn::circuit_protect::graph;
use crate::mem::card_parts;
use crate::mem::mem_12_supply::{card_supply, shared_supply};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::Kind;
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::{Cause, Conducts, Feed, PowerState};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Seq9;

/// The figure with the voltage a part's supply has to fall below
const OFF_VOLTS: &str = "power_off_volts";

/// The figure with the resistance a switch or regulator puts on its output while it is off
const DISCHARGE: &str = "output_discharge";

static META: CheckMeta = CheckMeta {
    id: "SEQ-9",
    category: "SEQ",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "card_off_volts",
            default: 0.5,
            unit: "V",
            doc: "the voltage the supply of an SD card has to fall below in a power cycle (SD Physical Layer Simplified Specification 9.10 section 6.4.1.3)",
            choices: &[],
        },
        Param {
            name: "off_time",
            default: 0.1,
            unit: "s",
            doc: "how long firmware is taken to keep a supply off in a power cycle",
            choices: &[],
        },
    ],
};

/// A part that starts anew only once its supply has fallen far enough
struct Load {
    part: PartId,
    pins: Vec<PinId>,
    net: NetId,
    volts: f64,
    source: Provenance,
}

/// A resistance from a rail to ground while its switch is off
struct Leak {
    ohms: f64,
    parts: Vec<PartId>,
    source: Provenance,
}

/// How a rail falls once it is off
struct Fall {
    farads: f64,
    capacitors: BTreeSet<PartId>,
    leaks: Vec<Leak>,
    /// Seconds to the lowest voltage a load asks for; `None` with nothing but the loads to discharge it
    seconds: Option<f64>,
}

impl Check for Seq9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The rails that firmware switches, with an SD card or a part whose data gives the voltage its supply has to fall
    /// below, and capacitors that the switch and the resistors to ground do not discharge that far in time. A load
    /// switch or regulator whose data and circuit say nothing of a discharge is left out; a transistor has none.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut rails: BTreeMap<(PartId, NetId), (&Feed, Vec<Load>)> = BTreeMap::new();
        for load in loads(cx) {
            if let Some(feed) = switch(cx, load.net) {
                let (_, on) = rails
                    .entry((feed.part, feed.to))
                    .or_insert_with(|| (feed, Vec::new()));
                on.push(load);
            }
        }
        rails
            .into_values()
            .filter_map(|(feed, loads)| {
                let fall = fall(cx, feed, &loads)?;
                let slow = fall
                    .seconds
                    .is_none_or(|seconds| seconds > cx.param(&META, "off_time"));
                slow.then(|| finding(cx, feed, &loads, &fall))
            })
            .collect()
    }
}

/// The cards in sockets, and the parts with [`OFF_VOLTS`] in the part database, once for each supply
fn loads(cx: &Ctx) -> Vec<Load> {
    let b = cx.board();
    let mut out: Vec<Load> = card_parts(cx)
        .into_iter()
        .filter(|part| cx.classes().get(*part).is_connector())
        .filter_map(|part| {
            let (pin, net) = card_supply(cx, part)?;
            Some(Load {
                part,
                pins: vec![pin],
                net,
                volts: cx.param(&META, "card_off_volts"),
                source: cx.param_source(&META, "card_off_volts"),
            })
        })
        .collect();
    for (part, entry) in &cx.part_data().entries {
        let figure = entry.data.figures.get(OFF_VOLTS).and_then(|f| f.max);
        let Some(volts) = figure.filter(|_| cx.fitted(*part)) else {
            continue;
        };
        let mut supplies: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for pin in cx
            .pins()
            .of_part(cx.view(), *part, |what| what == PinUse::Supply)
        {
            if let Some(net) = b.pin(pin).net {
                supplies.entry(net).or_default().push(pin);
            }
        }
        out.extend(supplies.into_iter().map(|(net, pins)| Load {
            part: *part,
            pins,
            net,
            volts,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        }));
    }
    out
}

/// The part that takes a load's supply off when a pin of a programmable part tells it to. A switch that a person works
/// stays off for longer.
fn switch<'c>(cx: &'c Ctx, net: NetId) -> Option<&'c Feed> {
    let nets = shared_supply(cx, net);
    cx.power_states().switches(net).into_iter().find(|feed| {
        nets.contains(&feed.to)
            && !nets.contains(&feed.from)
            && !programmed_drivers(cx, feed).is_empty()
    })
}

/// The pins of programmable parts that control a switch
fn programmed_drivers(cx: &Ctx, feed: &Feed) -> BTreeSet<PinId> {
    let is_programmed = |pin: &PinId| {
        let part = cx.board().pin(*pin).part;
        cx.classes().get(part).is_programmable()
    };
    feed.drivers().into_iter().filter(is_programmed).collect()
}

/// `None` without capacitors, when something else may discharge the rail, or when a value is not known
fn fall(cx: &Ctx, feed: &Feed, loads: &[Load]) -> Option<Fall> {
    let nets = shared_supply(cx, feed.to);
    let inside = inside(cx, feed, &nets)?;
    let mut leaks: Vec<Leak> = inside.leaks;
    if !inside.is_told && !cx.classes().get(feed.part).is_transistor() {
        leaks.push(own_discharge(cx, feed.part)?);
    }
    let mut farads = 0.0;
    let mut capacitors: BTreeSet<PartId> = BTreeSet::new();
    for net in &nets {
        for edge in cx.conduction().edges_at(*net) {
            let far = edge.far(*net);
            let ground = cx.power().is_ground(far);
            match edge.element {
                Element::Capacitor(Some(value)) if ground => {
                    farads += value;
                    capacitors.insert(edge.part);
                }
                Element::Capacitor(None) if ground => return None,
                Element::Resistor(_) if !nets.contains(&far) => {
                    leaks.extend(leak(cx, edge, far)?);
                }
                Element::Transistor { .. } | Element::PassGate | Element::Switch if ground => {
                    return None;
                }
                _ => {}
            }
        }
    }
    if capacitors.is_empty() {
        return None;
    }
    let conductance: f64 = leaks.iter().map(|leak| 1.0 / leak.ohms).sum();
    let seconds = if leaks.is_empty() {
        None
    } else {
        let tree = cx.power_tree();
        let from = tree.volts(feed.to).or_else(|| tree.volts(feed.from))?;
        let to = loads.iter().map(|load| load.volts).reduce(f64::min)?;
        Some(farads / conductance * (from / to).max(1.0).ln())
    };
    Some(Fall {
        farads,
        capacitors,
        leaks,
        seconds,
    })
}

/// What circuits of parts put from a rail to ground while its switch is off
#[derive(Default)]
struct Inside {
    leaks: Vec<Leak>,
    /// The circuit of the switch says what it does to its output, also where that is nothing
    is_told: bool,
}

/// The resistors and switches to ground inside the parts on `nets` while `feed` is switched off; `None` when it is not
/// known whether one discharges the rail, or how fast. A resistor of a load that may be there is one more thing of the
/// loads that is not counted.
fn inside(cx: &Ctx, feed: &Feed, nets: &BTreeSet<NetId>) -> Option<Inside> {
    let conduction = cx.conduction();
    let mut out = Inside::default();
    let mut off: Option<PowerState> = None;
    for (i, inner) in &conduction.inner.edges {
        let edge = &conduction.edges[*i];
        let is_to_ground = [(edge.a, edge.b), (edge.b, edge.a)]
            .into_iter()
            .any(|(rail, far)| nets.contains(&rail) && cx.power().is_ground(far));
        if !is_to_ground || !matches!(inner.kind, Kind::Contact | Kind::Resistor) {
            continue;
        }
        let is_own = edge.part == feed.part;
        let state = off.get_or_insert_with(|| switched_off(cx, feed));
        let conducts = cx.power_states().conducts(graph(cx), *i, state);
        let ohms = inner.ohms.as_ref().and_then(|o| o.max.or(o.typ));
        match (conducts, ohms.filter(|ohms| *ohms > 0.0)) {
            (Conducts::No, _) => {}
            (Conducts::Yes, Some(ohms)) => out.leaks.push(Leak {
                ohms,
                parts: vec![edge.part],
                source: inner.source(),
            }),
            _ if is_own || inner.kind == Kind::Contact => return None,
            _ => continue,
        }
        out.is_told |= is_own;
    }
    // An element of the switch that is not followed may discharge the rail as well
    let is_at = |pins: &[PinId], test: &dyn Fn(NetId) -> bool| {
        let mut nets = pins.iter().filter_map(|pin| cx.board().pin(*pin).net);
        nets.any(test)
    };
    let mut stopped = conduction.inner.stopped.iter();
    let is_open = stopped.any(|s| {
        s.part == feed.part
            && is_at(&s.pins, &|net| nets.contains(&net))
            && is_at(&s.pins, &|net| cx.power().is_ground(net))
    });
    (!is_open).then_some(out)
}

/// The state in which the programmable parts that control `feed` have switched it off
fn switched_off(cx: &Ctx, feed: &Feed) -> PowerState {
    let drivers = programmed_drivers(cx, feed).into_iter();
    let causes = drivers.map(Cause::SwitchedOff).collect();
    let name = "switched off".to_owned();
    let states = cx.power_states();
    states.state(
        name,
        causes,
        &BTreeMap::new(),
        cx.power_tree(),
        crate::conn::circuit_protect::graph(cx),
    )
}

/// What the part data says a switch or regulator does to its output while it is off
fn own_discharge(cx: &Ctx, part: PartId) -> Option<Leak> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get(DISCHARGE)?;
    Some(Leak {
        ohms: figure.max.or(figure.typ).filter(|ohms| *ohms > 0.0)?,
        parts: vec![part],
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// The way to ground through a resistor on the rail that leads to `far`: nothing inside for one that ends elsewhere,
/// such as a pull-up. `None` when a value does not read.
fn leak(cx: &Ctx, edge: &Edge, far: NetId) -> Option<Option<Leak>> {
    let Element::Resistor(first) = edge.element else {
        return Some(None);
    };
    let mut ohms = first?;
    let mut parts = vec![edge.part];
    if !cx.power().is_ground(far) {
        if cx.power().is_power_net(far) {
            return Some(None);
        }
        let graph = cx.conduction();
        let on = graph
            .reach(cx.power(), far, Mode::Dc, Limits::default())
            .into_iter()
            .find(|path| {
                cx.power().is_ground(path.end)
                    && path.edges.iter().all(|i| {
                        let next = &graph.edges[*i];
                        next.part != edge.part && matches!(next.element, Element::Resistor(_))
                    })
            });
        let Some(path) = on else {
            return Some(None);
        };
        ohms += path.ohms?;
        parts.extend(graph.parts(&path));
    }
    let source = Provenance::Derived {
        rule: "the resistors from the rail to ground".to_owned(),
    };
    Some((ohms > 0.0).then_some(Leak {
        ohms,
        parts,
        source,
    }))
}

fn finding(cx: &Ctx, feed: &Feed, loads: &[Load], fall: &Fall) -> Finding {
    let b = cx.board();
    let rail = &b.net(feed.to).name;
    let switch = &b.part(feed.part).designator;
    let held = format!(
        "{rail} keeps the charge of {} ({}) when {switch} switches it off",
        designators(cx, fall.capacitors.iter().copied()),
        format_si(fall.farads, Unit::Farad),
    );
    let how = match fall.seconds {
        None => "nothing but its loads discharges it".to_owned(),
        Some(seconds) => format!(
            "it takes {:.0} ms to discharge through {}",
            seconds * 1e3,
            designators(cx, fall.leaks.iter().flat_map(|leak| leak.parts.clone())),
        ),
    };
    let wants: Vec<String> = loads
        .iter()
        .map(|load| {
            format!(
                "{} has to fall below {}",
                pin_list(cx, &load.pins),
                format_si(load.volts, Unit::Volt)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(feed.part)
        .net(feed.to)
        .related_parts(loads.iter().map(|load| load.part))
        .related_pins(loads.iter().flat_map(|load| load.pins.clone()))
        .related_parts(fall.capacitors.iter().copied())
        .related_parts(fall.leaks.iter().flat_map(|leak| leak.parts.clone()))
        .candidate()
        .message(format!(
            "{held}, and {how}: {} for a full power-on reset, which a short off time may not reach",
            wants.join(", ")
        ))
        .fact(
            format!("{switch} switches {rail}"),
            "by a pin",
            feed.control.source.clone(),
        );
    for load in loads {
        f = f.fact(
            format!("{} off voltage", b.part(load.part).designator),
            format_si(load.volts, Unit::Volt),
            load.source.clone(),
        );
    }
    for leak in &fall.leaks {
        f = f.fact(
            format!(
                "discharge by {}",
                designators(cx, leak.parts.iter().copied())
            ),
            format_si(leak.ohms, Unit::Ohm),
            leak.source.clone(),
        );
    }
    if fall.seconds.is_some() {
        f = f.fact(
            "off_time",
            format!("{:.0} ms", cx.param(&META, "off_time") * 1e3),
            cx.param_source(&META, "off_time"),
        );
    }
    f.fix(
        "a load switch with output discharge, a transistor that discharges the rail while the switch is off, or a \
         resistor to ground sized for the off time",
    )
    .build()
}

inventory::submit!(Registered(&Seq9));

#[cfg(test)]
mod tests {
    use crate::Finding;
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;

    /// A load that starts anew below 0.7 V, with 10 µF, behind a load switch that U2 drives and that has 3.3 V. `keys`
    /// are those of the resistor from OUT to ground.
    fn behind_a_switch(keys: &str) -> Vec<Finding> {
        let rows: [Row; 5] = [
            port!("J1", "+3V3"),
            (
                "U1",
                "Power:OWN1",
                "OWN1",
                &[
                    ("IN", "power_in", "+3V3"),
                    ("OUT", "power_out", "+3V3_SW"),
                    ("EN", "input", "/EN"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            mcu!("U2", "+3V3", "/EN"),
            two!("C1", "Device:C", "10u", "+3V3_SW", "GND"),
            (
                "U3",
                "Interface:TCA9535",
                "TCA9535",
                &[("VCC", "power_in", "+3V3_SW"), ("GND", "power_in", "GND")],
            ),
        ];
        let circuit = format!(
            "[[part.circuit.switch]]\nbetween = [\"IN\", \"OUT\"]\non = {{ high = [\"EN\"] }}\noff = \"blocks\"\n\
             doc = \"D p. 2\"\n[[part.circuit.resistor]]\nbetween = [\"OUT\", \"GND\"]\n{keys}\ndoc = \"D p. 3\"\n"
        );
        let file = own(
            &["IN", "OUT", "EN", "GND"],
            "class = \"load switch\"",
            &circuit,
        );
        found(&super::Seq9, &rows, "", &file)
    }

    #[test]
    fn the_discharge_resistor_of_the_circuit_counts_while_it_is_there() {
        // 10 µF from 3.3 V to 0.7 V take 1.55 time constants: 2 ms with 120 Ω, 1.55 s with 100 kΩ
        assert_eq!(
            behind_a_switch("ohms = { typ = 120.0 }\non = { low = [\"EN\"] }"),
            []
        );
        let slow = one(behind_a_switch(
            "ohms = { typ = 100e3 }\non = { low = [\"EN\"] }",
        ));
        assert_eq!(slow.fingerprint_names(), "SEQ-9:net +3V3_SW|part U1");
        assert!(
            slow.message.contains("1551 ms to discharge through U1"),
            "{}",
            slow.message
        );
        assert!(format!("{:?}", slow.facts).contains("D p. 3"), "{slow:#?}");
        // There only while the switch is on
        let gone = one(behind_a_switch(
            "ohms = { typ = 120.0 }\non = { high = [\"EN\"] }",
        ));
        assert!(
            gone.message.contains("nothing but its loads"),
            "{}",
            gone.message
        );
    }

    #[test]
    fn a_discharge_of_unknown_size_is_not_judged() {
        assert_eq!(behind_a_switch("on = { low = [\"EN\"] }"), []);
    }

    #[test]
    fn rails_that_keep_their_charge() {
        // Q1 switches the card in J1 and Q2 the expander U2 with nothing to discharge the rail, Q3 the card in J3 with
        // 100 kΩ. Right: Q4 with 1 kΩ, U5 (a load switch with a discharge of its own), U3 that is always on
        let found = crate::testing::fingerprints(&super::Seq9, "seq-9_switched_supplies");
        assert_eq!(
            found,
            [
                "SEQ-9:net /VDD_CARD1|part Q1",
                "SEQ-9:net /VDD_CARD3|part Q3",
                "SEQ-9:net /VDD_EXP|part Q2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn supplies_of_a_processor() {
        // The AM62x asks for less than 300 mV on every supply: Q1 leaves the charge on the 3.3 V of U1. Right: Q2 with
        // 1 kΩ to ground, 24 ms for U2
        let found = crate::testing::fingerprints(&super::Seq9, "seq-9_processor_supplies");
        assert_eq!(found, ["SEQ-9:net +3V3_A|part Q1"], "{found:?}");
    }
}
