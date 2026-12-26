//! `BKF-3` Backfeed through a MOSFET body diode in a translator, or through the pass gate of an integrated one

use super::bkf_1::OFF_CURRENT_MAX;
use super::bkf_clamps::diode_current;
use super::bkf_lines::holds_high;
use super::circuit_paths::{InnerWay, in_state, listed, states_of};
use crate::conn::circuit_protect::graph;
use crate::i2c::offbus_devices::off_while;
use crate::lvl::level_links::{Network, rail};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::{InnerEdge, Kind, When};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::power_states::{Conducts, OffWhile, PowerState};
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf3;

static META: CheckMeta = CheckMeta {
    id: "BKF-3",
    category: "BKF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[OFF_CURRENT_MAX],
};

/// The way from a rail that is on through one channel of a translator into a rail that is off
struct Way {
    /// The channel, from the line that is high to the one behind it
    edge: Edge,
    through: Through,
    /// The output that holds the low side high; `None` for its pull-ups
    holder: Option<PinId>,
    volts: f64,
    /// The resistance on both sides of the channel, and its own where that is known
    ohms: f64,
    amps: f64,
    why: Fact<OffWhile>,
}

/// What passes the level on
enum Through {
    /// The body diode of a transistor with this gate
    Diode { gate: NetId },
    /// A switch inside a chip, by its circuit
    Switch(Switch),
}

struct Switch {
    /// Those that decide whether it is closed
    pins: Vec<PinId>,
    source: Provenance,
    is_sure: bool,
    /// The state in which it passes most
    state: String,
}

impl Way {
    fn switch(&self) -> Option<&Switch> {
        match &self.through {
            Through::Diode { .. } => None,
            Through::Switch(switch) => Some(switch),
        }
    }

    fn is_sure(&self) -> bool {
        self.switch().is_none_or(|switch| switch.is_sure)
    }
}

impl Check for Bkf3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The channels of translators between two signal lines that pass the level of a line that is high to one with a
    /// pull-up to a rail that is off: the body diode of a transistor with its gate on a rail, and the switch of a chip
    /// whose circuit says up to which supply it passes. One finding for each pair of rails.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limit = cx.param(&META, OFF_CURRENT_MAX.name);
        let mut pairs: BTreeMap<(NetId, NetId), Vec<Way>> = BTreeMap::new();
        let conduction = cx.conduction();
        let mut ways: Vec<Way> = Vec::new();
        for (i, edge) in conduction.edges.iter().enumerate() {
            match conduction.inner.edges.get(&i) {
                None if edge.element == Element::BodyDiode => ways.extend(diode_way(cx, edge)),
                Some(inner) if is_pass_gate(inner) => {
                    let back = Edge {
                        a: edge.b,
                        b: edge.a,
                        pins: (edge.pins.1, edge.pins.0),
                        ..*edge
                    };
                    let both = [*edge, back].into_iter();
                    ways.extend(both.filter_map(|edge| switch_way(cx, (i, edge), inner, limit)));
                }
                _ => {}
            }
        }
        for way in ways.into_iter().filter(|way| way.amps > limit) {
            pairs
                .entry((way.why.value.on, way.why.value.off))
                .or_default()
                .push(way);
        }
        pairs
            .into_iter()
            .filter_map(|((on, off), ways)| finding(cx, on, off, ways))
            .collect()
    }
}

/// The two sides of a channel, with the one high and the pull-ups of the other on a rail that is off meanwhile
struct Sides {
    /// The output that holds the high line; `None` for its pull-ups
    holder: Option<PinId>,
    /// The voltage of the high line and the resistance it is seen through
    high: (f64, f64),
    /// The same of the other line, with its rail at 0 V
    behind: (f64, f64),
    why: Fact<OffWhile>,
}

/// The sides of a channel from `edge.a` to `edge.b`; `None` when it is not between two signal lines, and when the
/// rail behind it is on with the one in front. A chip does not hold its own line high.
fn sides(cx: &Ctx, edge: &Edge) -> Option<Sides> {
    let power = cx.power();
    if power.is_power_net(edge.a) || power.is_power_net(edge.b) {
        return None;
    }
    let low = Network::around(cx, edge.a)?;
    let high = Network::around(cx, edge.b)?;
    // Joined by a resistor besides the channel: no translator
    if low.nets.contains(&edge.b) {
        return None;
    }
    let High { on, holder, driven } = high_level(cx, &low, edge.part)?;
    let (off, why) = high.pull_up_rails(cx).into_iter().find_map(|off| {
        let why = off_while(cx, off, on)?;
        Some((off, why))
    })?;
    let volts_of = |net: NetId| cx.power_tree().volts(net);
    let off_volts = |net: NetId| {
        if net == off { Some(0.0) } else { volts_of(net) }
    };
    Some(Sides {
        holder,
        high: low.level_with(cx, driven, edge.a, &volts_of)?,
        behind: high.level_with(cx, None, edge.b, &off_volts)?,
        why,
    })
}

/// The way through a body diode; `None` for a transistor that is no translator
fn diode_way(cx: &Ctx, diode: &Edge) -> Option<Way> {
    let power = cx.power();
    if power.is_power_net(diode.a) || power.is_power_net(diode.b) {
        return None;
    }
    let gate = translator_gate(cx, diode)?;
    let sides = sides(cx, diode)?;
    let ((volts, before), (rest, behind)) = (sides.high, sides.behind);
    let (volts, ohms) = (volts - rest, before + behind);
    Some(Way {
        edge: *diode,
        through: Through::Diode { gate },
        holder: sides.holder,
        volts,
        ohms,
        amps: diode_current(volts, ohms),
        why: sides.why,
    })
}

/// Whether a way inside a chip is the switch of a pass-gate translator: it passes a level only up to a supply
fn is_pass_gate(inner: &InnerEdge) -> bool {
    inner.kind == Kind::Contact && (inner.has_other_limit || !inner.passes_up_to.is_empty())
}

/// The way through the switch of a chip from `edge.a` to `edge.b`, in the state that says most; `None` when it is
/// surely open, or passes no more than `limit`, in every state with the one rail on and the other off
fn switch_way(cx: &Ctx, (i, edge): (usize, Edge), inner: &InnerEdge, limit: f64) -> Option<Way> {
    let mut sides = sides(cx, &edge)?;
    let ((volts, before), (rest, behind)) = (sides.high, sides.behind);
    let own = inner.ohms.as_ref().and_then(|o| o.typ.or(o.max).or(o.min));
    let ohms = before + own.unwrap_or(0.0) + behind;
    let mut found: Vec<(f64, InnerWay, &PowerState)> = Vec::new();
    for state in states_of(cx, &sides.why.value) {
        let conducts = cx.power_states().conducts(graph(cx), i, state);
        // The line behind it gets no higher than the limit of the switch, whatever stands in front
        let up_to = gate_limit(cx, inner, state);
        let amps = ((volts - rest) / ohms).min((up_to - rest) / behind);
        if conducts != Conducts::No && amps > limit {
            let way = InnerWay {
                part: edge.part,
                inner,
                conducts,
            };
            found.push((amps, way, state));
        }
    }
    let names = found.iter().map(|(_, _, state)| state.name.as_str());
    sides.why.value.states = listed(cx, &names.collect());
    // The first of the best: a sure one before one that is not
    let (amps, way, state) = found.into_iter().reduce(|best, next| {
        let rank = |(amps, way, _): &(f64, InnerWay, &PowerState)| (way.is_sure(), *amps);
        if rank(&next) > rank(&best) {
            next
        } else {
            best
        }
    })?;
    let mut pins: Vec<PinId> = Vec::new();
    inner.when.each(&mut |term| {
        if let When::High(pin) | When::Low(pin) = term {
            pins.push(*pin);
        }
    });
    Some(Way {
        edge,
        through: Through::Switch(Switch {
            pins,
            source: way.source(cx),
            is_sure: way.is_sure(),
            state: state.name.clone(),
        }),
        holder: sides.holder,
        volts: volts - rest,
        ohms,
        amps,
        why: sides.why,
    })
}

/// The highest level that a switch passes in a state: that of the lowest supply it depends on, 0 V for one that is
/// off. Infinite where nothing says it.
fn gate_limit(cx: &Ctx, inner: &InnerEdge, state: &PowerState) -> f64 {
    let limit = |pin: &PinId| {
        let net = cx.board().pin(*pin).net?;
        if state.is_off(net) {
            return Some(0.0);
        }
        let given = state.voltage(net).map(|span| span.nominal);
        let usual = || {
            let volts = cx.power_tree().volts(net);
            volts.filter(|_| state.has_usual_voltage(net))
        };
        given.or_else(usual)
    };
    let limits = inner.passes_up_to.iter().filter_map(limit);
    limits.fold(f64::INFINITY, f64::min)
}

/// The gate net of the transistor of a body diode, when a rail holds it: directly or by a resistor
fn translator_gate(cx: &Ctx, diode: &Edge) -> Option<NetId> {
    let gate = cx.conduction().edges_at(diode.a).find_map(|edge| {
        let ends = [edge.a, edge.b];
        match edge.element {
            Element::Transistor { control }
                if edge.part == diode.part
                    && ends.contains(&diode.a)
                    && ends.contains(&diode.b) =>
            {
                control
            }
            _ => None,
        }
    })?;
    let power = cx.power();
    let held = if power.is_power_net(gate) {
        power.is_rail(gate)
    } else {
        !Network::around(cx, gate)?.pull_up_rails(cx).is_empty()
    };
    held.then_some(gate)
}

/// What makes the low side of a translator high
struct High {
    on: NetId,
    /// The output that does; `None` for pull-ups
    holder: Option<PinId>,
    /// The net that output holds, and its voltage
    driven: Option<(NetId, f64)>,
}

/// What makes the low side high: an output that drives both ways, else the pull-ups, else a pin that may drive. The pins
/// of the translator itself only pass a level on.
fn high_level(cx: &Ctx, low: &Network, translator: PartId) -> Option<High> {
    let b = cx.board();
    let by_pin = |sure: bool| {
        low.nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .filter(|pin| b.pin(*pin).part != translator)
            .find_map(|pin| {
                let drive = holds_high(cx, pin)?;
                if sure && drive == Drive::Bidirectional {
                    return None;
                }
                let supply = rail(cx, pin)?;
                Some(High {
                    on: supply.net,
                    holder: Some(pin),
                    driven: Some((b.pin(pin).net?, supply.volts)),
                })
            })
    };
    by_pin(true)
        .or_else(|| {
            let on = low.pull_up_rails(cx).into_iter().next()?;
            Some(High {
                on,
                holder: None,
                driven: None,
            })
        })
        .or_else(|| by_pin(false))
}

fn finding(cx: &Ctx, on: NetId, off: NetId, ways: Vec<Way>) -> Option<Finding> {
    let b = cx.board();
    // What is not sure does not make the rest an estimate
    let (sure, unsure): (Vec<Way>, Vec<Way>) = ways.into_iter().partition(Way::is_sure);
    let (ways, maybe) = if sure.is_empty() {
        (unsure, Vec::new())
    } else {
        (sure, unsure)
    };
    let worst = ways.iter().max_by(|x, y| x.amps.total_cmp(&y.amps))?;
    let (from, to) = (&b.net(on).name, &b.net(off).name);
    let parts: BTreeSet<PartId> = ways.iter().map(|way| way.edge.part).collect();
    let maybe: BTreeSet<PartId> = maybe.iter().map(|way| way.edge.part).collect();
    let maybe: Vec<PartId> = maybe.difference(&parts).copied().collect();
    let mut why = worst.why.value.clone();
    // In all the states of its ways; a way without a list has the one with everything on
    let states: BTreeSet<&str> = ways
        .iter()
        .flat_map(|way| &way.why.value.states)
        .map(String::as_str)
        .collect();
    why.states = if ways.iter().any(|way| way.why.value.states.is_empty()) {
        Vec::new()
    } else {
        listed(cx, &states)
    };
    let also = match maybe.len() {
        0 => String::new(),
        _ => format!(
            ". Whether {} does too is not known",
            designators(cx, maybe.iter().copied())
        ),
    };
    let mut f = cx
        .finding(&META)
        .nets([on, off])
        .related_parts(parts.iter().copied())
        .related_parts(maybe)
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "{to} is off when {}: {} then pass the high level of the {from} side on, and its pull-ups feed {to} with up to {} a line{also}",
            why.reason(b),
            passing_parts(cx, &ways, worst),
            format_si(worst.amps, Unit::Ampere),
        ))
        .while_off(&why)
        .fact(format!("{to} off"), why.reason(b), worst.why.source.clone());
    let mut told: BTreeSet<PartId> = BTreeSet::new();
    for way in &ways {
        f = f
            .related_nets([way.edge.a, way.edge.b])
            .related_pins(way.holder)
            .input(format!("{}.volts", b.pin_name(way.edge.pins.0)), way.volts)
            .input(format!("{}.ohms", b.pin_name(way.edge.pins.0)), way.ohms);
        match &way.through {
            Through::Diode { gate } => f = f.related_nets([*gate]),
            Through::Switch(switch) => {
                f = f.related_pins(switch.pins.iter().copied());
                if told.insert(way.edge.part) {
                    let name = &b.part(way.edge.part).designator;
                    f = f.fact(
                        format!("switches inside {name}"),
                        "closed",
                        switch.source.clone(),
                    );
                }
            }
        }
    }
    if let Some(volts) = cx.power_tree().voltage(on) {
        f = f.fact(
            format!("{from} voltage"),
            format_si(volts.value.0.nominal, Unit::Volt),
            volts.source.clone(),
        );
    }
    Some(
        f.fact(
            OFF_CURRENT_MAX.name,
            format_si(cx.param(&META, OFF_CURRENT_MAX.name), Unit::Ampere),
            cx.param_source(&META, OFF_CURRENT_MAX.name),
        )
        .fix("the high side's rail on whenever the low side is, or a translator with Ioff on both ports")
        .build(),
    )
}

/// `the body diodes of the translator Q1 and the switches inside U1`, with the state of the worst way where the reason
/// tells of another one
fn passing_parts(cx: &Ctx, ways: &[Way], worst: &Way) -> String {
    let of = |is_switch: bool| -> BTreeSet<PartId> {
        let ways = ways.iter().filter(|w| w.switch().is_some() == is_switch);
        ways.map(|way| way.edge.part).collect()
    };
    let (transistors, chips) = (of(false), of(true));
    let mut words: Vec<String> = Vec::new();
    if !transistors.is_empty() {
        let names = designators(cx, transistors);
        words.push(format!("the body diodes of the translator {names}"));
    }
    if !chips.is_empty() {
        words.push(format!("the switches inside {}", designators(cx, chips)));
    }
    let state = worst.switch().map(|s| in_state(&s.state, &worst.why.value));
    and_list(&words) + &*state.unwrap_or_default()
}

inventory::submit!(Registered(&Bkf3));

#[cfg(test)]
mod tests {
    use crate::Finding;
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;

    /// A translator with one pass gate between 2.2 kΩ pull-ups to +3V3_A (port J1) and +5V_B (port J2), while a port is
    /// absent. `VREF` is on +3V3_A.
    fn pass_gate(keys: &str, enable: &str, absent: u8) -> Vec<Finding> {
        let rows: [Row; 6] = [
            port!("J1", "+3V3_A"),
            port!("J2", "+5V_B"),
            two!("R1", "Device:R", "2k2", "+3V3_A", "/A"),
            two!("R2", "Device:R", "2k2", "+5V_B", "/B"),
            (
                "U1",
                "Logic_LevelTranslator:OWN1",
                "OWN1",
                &[
                    ("VREF", "power_in", "+3V3_A"),
                    ("A", P, "/A"),
                    ("B", P, "/B"),
                    ("EN", "input", enable),
                    ("GND", "power_in", "GND"),
                ],
            ),
            mcu!("U2", "+3V3_A", "/EN"),
        ];
        let circuit = format!(
            "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"A\", \"B\"]\non = {{ high = [\"EN\"] }}\n\
             passes_up_to = \"VREF\"\n{keys}\ndoc = \"D p. 2\"\n"
        );
        let pins = ["VREF", "A", "B", "EN", "GND"];
        let file = own(&pins, "class = \"translator\"", &circuit);
        found(&super::Bkf3, &rows, &without(absent), &file)
    }

    const BLOCKS: &str = "off = \"blocks\"";

    #[test]
    fn a_pass_gate_feeds_the_rail_behind_it() {
        // 3.3 V over twice 2.2 kΩ are 750 µA
        let found = one(pass_gate(BLOCKS, "+3V3_A", 2));
        assert_eq!(found.fingerprint_names(), "BKF-3:net +3V3_A|net +5V_B");
        assert!(
            found.message.contains("the switches inside U1 then pass"),
            "{}",
            found.message
        );
        assert!(found.message.contains("750 µA"), "{}", found.message);
        assert!(
            format!("{:?}", found.facts).contains("D p. 2"),
            "{found:#?}"
        );
        assert!(!is_estimate(&found), "{found:#?}");
    }

    #[test]
    fn a_pass_gate_passes_nothing_without_the_supply_of_its_gate() {
        // The other way round +5V_B is on, and the reference that limits the switch is off
        assert_eq!(pass_gate(BLOCKS, "+5V_B", 1), []);
    }

    #[test]
    fn a_pass_gate_counts_only_while_it_may_be_closed() {
        assert_eq!(pass_gate(BLOCKS, "GND", 2), []);
        // Firmware decides: it may be closed
        assert!(is_estimate(&one(pass_gate(BLOCKS, "/EN", 2))));
    }

    #[test]
    fn translators_into_a_rail_that_is_off() {
        // Q1 and Q2 between pull-ups to the rail that stays on and one that is switched. Right: Q3 (100 kΩ on both
        // sides), Q4 (its high side stays on too), Q5 (the low side is the one switched off)
        let found = crate::testing::fingerprints(&super::Bkf3, "bkf-3_translator_body_diodes");
        assert_eq!(found, ["BKF-3:net +3V3|net +3V3_A"], "{found:?}");
    }
}
