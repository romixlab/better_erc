//! `ANA-27` Two-way current read in one direction only

use super::analog_path::{Across, adc_inputs, joined, sense_amps, shunt_of};
use super::{connected, shunts, units};
use crate::bat::lithium::chargers;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::analog::{AmpUnit, amp_supplies};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::ConverterKind;
use erc_model::system::primary_name;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana27;

static META: CheckMeta = CheckMeta {
    id: "ANA-27",
    category: "ANA",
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
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_shunt",
            default: 1.0,
            unit: "ohm",
            doc: "a resistor below this is a shunt or a part of the supply path",
            choices: &[],
        },
        Param {
            name: "max_filter",
            default: 1e3,
            unit: "ohm",
            doc: "the most resistance of a filter between the shunt and a sense input",
            choices: &[],
        },
    ],
};

/// Shunts in parallel between two nets
struct Shunt {
    parts: Vec<PartId>,
    nets: (NetId, NetId),
}

/// What measures the voltage of a shunt
struct Reader {
    part: PartId,
    /// The net of the shunt that has to be the higher one for the reading to rise; `None` for a reader that may read
    /// both directions, or of which that is not known
    rises: Option<NetId>,
    /// Why the other direction is lost, as the end of a sentence
    why: String,
    /// Where the part data says so
    doc: Option<String>,
    /// The pins that decide it
    pins: Vec<PinId>,
}

/// Why the current through a shunt flows both ways
enum BothWays {
    /// The project file says so for this net
    Stated(NetId),
    Battery {
        battery: PartId,
        charger: PartId,
        load: PartId,
        /// The net of the shunt that is the higher one while the battery is charged
        charge: NetId,
    },
    Motor(PartId),
}

impl Check for Ana27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The shunts whose current flows both ways, each with all that reads it: a finding for each reader when all of them
    /// lose the same direction. One that reads the other direction, or that is not understood, may cover it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut by_nets: BTreeMap<(NetId, NetId), Vec<PartId>> = BTreeMap::new();
        for (part, a, b) in shunts(cx, cx.param(&META, "max_shunt")) {
            by_nets.entry((a.min(b), a.max(b))).or_default().push(part);
        }
        let all: Vec<Shunt> = by_nets
            .into_iter()
            .map(|(nets, parts)| Shunt { parts, nets })
            .collect();
        let mut out = Vec::new();
        for shunt in &all {
            let readers = readers(cx, shunt, &all);
            let Some(rises) = readers.first().and_then(|r| r.rises) else {
                continue;
            };
            if readers.iter().any(|r| r.rises != Some(rises)) {
                continue;
            }
            if let Some(both) = both_ways(cx, shunt, &all) {
                out.extend(readers.iter().map(|r| finding(cx, shunt, r, &both)));
            }
        }
        out
    }
}

/// All that measures the voltage across the shunt
fn readers(cx: &Ctx, shunt: &Shunt, all: &[Shunt]) -> Vec<Reader> {
    let flat: Vec<(PartId, NetId, NetId)> = all
        .iter()
        .flat_map(|s| s.parts.iter().map(|p| (*p, s.nets.0, s.nets.1)))
        .collect();
    let mut out = amplifiers(cx, shunt, &flat);
    out.extend(
        units(cx, PartClass::Opamp)
            .iter()
            .filter_map(|unit| op_amp(cx, shunt, unit)),
    );
    out.extend(adc(cx, shunt));
    let known: BTreeSet<PartId> = out.iter().map(|r| r.part).collect();
    out.extend(others(cx, shunt, &known));
    out
}

/// The current-sense amplifiers across the shunt
fn amplifiers(cx: &Ctx, shunt: &Shunt, all: &[(PartId, NetId, NetId)]) -> Vec<Reader> {
    let (max_shunt, max_filter) = (cx.param(&META, "max_shunt"), cx.param(&META, "max_filter"));
    sense_amps(cx)
        .into_iter()
        .filter_map(|amp| {
            let Across { nets, positive, .. } =
                shunt_of(cx, (amp.pos, amp.neg), all, max_shunt, max_filter)?;
            if nets != shunt.nets {
                return None;
            }
            let grounded = |pin: &PinId| {
                let net = cx.board().pin(*pin).net;
                net.is_some_and(|n| cx.power().is_ground(n))
            };
            let one_way = cx
                .part_data()
                .get(amp.part)
                .and_then(|entry| entry.data.one_way_sense.as_ref())
                .filter(|stated| stated.is);
            let lost = connected(cx, amp.out).and_then(|_| match one_way {
                Some(stated) => Some((
                    "it has no reference input to raise its output".to_owned(),
                    Some(stated.doc.clone()),
                )),
                None if amp.references.is_empty() || !amp.references.iter().all(grounded) => None,
                None => Some(("its reference input is on ground".to_owned(), None)),
            });
            let pins = amp.references.clone();
            Some(match lost {
                Some((why, doc)) => Reader {
                    part: amp.part,
                    rises: Some(positive),
                    why,
                    doc,
                    pins,
                },
                None => unclear(amp.part),
            })
        })
        .collect()
}

fn unclear(part: PartId) -> Reader {
    Reader {
        part,
        rises: None,
        why: String::new(),
        doc: None,
        pins: Vec::new(),
    }
}

/// An op-amp channel that amplifies the voltage of the shunt against ground. Its network has to be a plain one: from each
/// input, resistors only to the shunt, to ground and, at the inverting input, to the output. With the negative supply on
/// ground the output then ends at ground in one direction.
fn op_amp(cx: &Ctx, shunt: &Shunt, unit: &AmpUnit) -> Option<Reader> {
    let power = cx.power();
    let (inp, inn, out) = (
        connected(cx, unit.inp)?,
        connected(cx, unit.inn)?,
        connected(cx, unit.out)?,
    );
    let ends = [shunt.nets.0, shunt.nets.1];
    let live = |net: NetId| ends.contains(&net) && !power.is_ground(net);
    let reach = |net: NetId| -> Option<BTreeSet<NetId>> {
        if ends.contains(&net) || power.is_power_net(net) {
            return Some(BTreeSet::from([net]));
        }
        let mut far = BTreeSet::new();
        for edge in cx
            .conduction()
            .edges_at(net)
            .filter(|e| e.part != unit.part)
        {
            match edge.element {
                Element::Resistor(_) => {
                    far.insert(edge.far(net));
                }
                Element::Capacitor(_) => {}
                _ => return None,
            }
        }
        Some(far)
    };
    let (pos, neg) = (reach(inp), reach(inn));
    let touches = [&pos, &neg]
        .into_iter()
        .flatten()
        .any(|nets| nets.iter().any(|n| live(*n)));
    let (Some(pos), Some(neg)) = (pos, neg) else {
        return touches.then(|| unclear(unit.part));
    };
    if !touches {
        return None;
    }
    let at = |nets: &BTreeSet<NetId>| -> Option<NetId> {
        ends.into_iter().find(|n| live(*n) && nets.contains(n))
    };
    let plain = |nets: &BTreeSet<NetId>, feedback: bool| {
        nets.iter()
            .all(|n| ends.contains(n) || power.is_ground(*n) || (feedback && *n == out))
    };
    let (_, lower) = amp_supplies(cx.board(), unit.part);
    let single = !lower.is_empty() && lower.iter().all(|n| power.is_ground(*n));
    // Both nets of a shunt away from ground have to be read: one alone is a voltage, not the current
    let grounded = ends.iter().any(|n| power.is_ground(*n));
    let (high, low) = (at(&pos), at(&neg));
    let both = high.is_some() && low.is_some();
    if !(grounded || both) {
        return None;
    }
    let undriven = [inp, inn]
        .into_iter()
        .filter(|n| !ends.contains(n) && !power.is_power_net(*n))
        .all(|n| !driven(cx, n));
    if !(single && plain(&pos, false) && plain(&neg, true) && neg.contains(&out) && undriven) {
        return Some(unclear(unit.part));
    }
    let other = |net: NetId| if net == ends[0] { ends[1] } else { ends[0] };
    let rises = match (high, low) {
        (Some(h), Some(l)) if h == l => None,
        (Some(h), _) => Some(h),
        (None, Some(l)) => Some(other(l)),
        (None, None) => None,
    };
    Some(Reader {
        rises,
        why: "its network refers the output to ground, and so does its negative supply".to_owned(),
        pins: unit.out.into_iter().collect(),
        ..unclear(unit.part)
    })
}

/// Whether an output drives the net
fn driven(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|pin| {
        cx.fitted(b.pin(pin).part)
            && matches!(
                b.pin(pin).etype.get(),
                Some(EcadPinType::Output | EcadPinType::PowerOut)
            )
    })
}

/// The ADC inputs of a controller straight on a shunt to ground. Nothing may lift the input: no resistor to a rail and no
/// output on the way.
fn adc(cx: &Ctx, shunt: &Shunt) -> Vec<Reader> {
    let power = cx.power();
    let live = match shunt.nets {
        (ground, net) | (net, ground) if power.is_ground(ground) && !power.is_power_net(net) => net,
        _ => return Vec::new(),
    };
    let resistors = |edge: &Edge| match edge.element {
        Element::Resistor(_) if !shunt.parts.contains(&edge.part) => Some(0.0),
        _ => None,
    };
    let mut by_part: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for input in adc_inputs(cx, live) {
        let part = cx.board().pin(input.pin).part;
        if matches!(cx.classes().get(part), PartClass::Mcu | PartClass::Soc) {
            by_part.entry(part).or_default().push(input.pin);
        }
    }
    let lifted = joined(cx, live, 0.0, false, &resistors)
        .into_keys()
        .any(|n| power.is_rail(n) || (!power.is_ground(n) && driven(cx, n)));
    by_part
        .into_iter()
        .map(|(part, pins)| {
            if lifted {
                unclear(part)
            } else {
                Reader {
                    rises: Some(live),
                    why: "its ADC reads no voltage below ground".to_owned(),
                    pins,
                    ..unclear(part)
                }
            }
        })
        .collect()
}

/// The other ICs with sense inputs at both ends of the shunt, such as a fuel gauge
fn others(cx: &Ctx, shunt: &Shunt, known: &BTreeSet<PartId>) -> Vec<Reader> {
    let b = cx.board();
    let max_filter = cx.param(&META, "max_filter");
    let filter = |edge: &Edge| match edge.element {
        Element::Resistor(ohms) if !shunt.parts.contains(&edge.part) => ohms,
        _ => None,
    };
    let side = |net: NetId| -> BTreeSet<PartId> {
        let mut nets = joined(cx, net, max_filter, true, &filter);
        nets.retain(|n, _| *n == net || !cx.power().is_power_net(*n));
        nets.into_keys()
            .flat_map(|n| net_pins(b, n))
            .filter(|pin| cx.pins().what(*pin) == Some(PinUse::Sense))
            .map(|pin| b.pin(pin).part)
            .filter(|part| cx.fitted(*part) && !known.contains(part))
            .collect()
    };
    side(shunt.nets.0)
        .intersection(&side(shunt.nets.1))
        .map(|part| unclear(*part))
        .collect()
}

/// Why the current of the shunt flows both ways; `None` when nothing says so, or the project says that it does not
fn both_ways(cx: &Ctx, shunt: &Shunt, all: &[Shunt]) -> Option<BothWays> {
    let (x, y) = shunt.nets;
    let ends = [x, y];
    // A net that another shunt leaves too may share its current out
    let own = |net: &NetId| {
        !cx.power().is_ground(*net)
            && !all
                .iter()
                .any(|s| s.nets != shunt.nets && (s.nets.0 == *net || s.nets.1 == *net))
    };
    let stated: Vec<(NetId, bool)> = ends
        .into_iter()
        .filter(own)
        .filter_map(|net| Some((net, cx.project_net(net)?.bidirectional?)))
        .collect();
    if stated.iter().any(|(_, both)| !both) {
        return None;
    }
    if let Some((net, _)) = stated.first() {
        return Some(BothWays::Stated(*net));
    }
    [(x, y), (y, x)].into_iter().find_map(|(near, far)| {
        supply_lead(cx, shunt, near, far)
            .or_else(|| return_lead(cx, shunt, near, far))
            .or_else(|| motor_phase(cx, shunt, near, far))
    })
}

/// The nets joined to `from` by a path that carries a supply current: small resistors, fuses, ferrites and transistors,
/// the shunt itself left out. A transistor that a charger controls is the charger's own pass element.
fn supply_path(
    cx: &Ctx,
    shunt: &Shunt,
    from: NetId,
    chargers: &[(PartId, NetId)],
) -> BTreeSet<NetId> {
    let b = cx.board();
    let max_shunt = cx.param(&META, "max_shunt");
    let pass = |edge: &Edge| {
        let passed = match edge.element {
            _ if shunt.parts.contains(&edge.part) => false,
            Element::Resistor(ohms) => ohms.is_some_and(|r| r < max_shunt),
            Element::Ferrite | Element::Short | Element::Fuse => true,
            Element::Transistor { control } => control.is_some_and(|gate| {
                !net_pins(b, gate).any(|pin| {
                    let part = b.pin(pin).part;
                    chargers.iter().any(|(charger, _)| *charger == part)
                })
            }),
            _ => false,
        };
        passed.then_some(0.0)
    };
    joined(cx, from, 0.0, true, &pass).into_keys().collect()
}

/// A converter, a charger left out, that takes its current from one of `nets`
fn load_on(cx: &Ctx, nets: &BTreeSet<NetId>, charger: PartId) -> Option<PartId> {
    let takes = |input: Option<NetId>| input.is_some_and(|n| nets.contains(&n));
    cx.power_tree()
        .converters
        .iter()
        .find(|c| c.kind != ConverterKind::Charger && c.part != charger && takes(c.power_input))
        .map(|c| c.part)
}

/// The batteries on `nets`, by part
fn batteries(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    parts_on(cx, nets, &|class| class == PartClass::Battery)
}

fn parts_on(
    cx: &Ctx,
    nets: &BTreeSet<NetId>,
    keep: &dyn Fn(PartClass) -> bool,
) -> BTreeSet<PartId> {
    let b = cx.board();
    nets.iter()
        .filter(|n| !cx.power().is_ground(**n))
        .flat_map(|n| net_pins(b, *n))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && keep(cx.classes().get(*part)))
        .collect()
}

/// A shunt between a battery and the node that both its charger and a converter are on
fn supply_lead(cx: &Ctx, shunt: &Shunt, near: NetId, far: NetId) -> Option<BothWays> {
    let power = cx.power();
    if power.is_ground(near) || power.is_ground(far) {
        return None;
    }
    let chargers = chargers(cx);
    let pack = supply_path(cx, shunt, near, &chargers);
    let node = supply_path(cx, shunt, far, &chargers);
    if pack.contains(&far) || chargers.iter().any(|(_, net)| pack.contains(net)) {
        return None;
    }
    let (charger, _) = *chargers.iter().find(|(_, net)| node.contains(net))?;
    let load = load_on(cx, &node, charger)?;
    // A connector is the battery's only where the charger has no other battery to charge
    let connector = |nets: &BTreeSet<NetId>| parts_on(cx, nets, &|class| class.is_connector());
    let battery = batteries(cx, &pack).first().copied().or_else(|| {
        let elsewhere = batteries(cx, &node).is_empty() && connector(&node).is_empty();
        connector(&pack).first().copied().filter(|_| elsewhere)
    })?;
    Some(BothWays::Battery {
        battery,
        charger,
        load,
        charge: far,
    })
}

/// A shunt between the negative terminal of a battery and ground, where the charger and a converter return
fn return_lead(cx: &Ctx, shunt: &Shunt, near: NetId, far: NetId) -> Option<BothWays> {
    let b = cx.board();
    let power = cx.power();
    let chargers = chargers(cx);
    let pack = supply_path(cx, shunt, near, &chargers);
    let node = supply_path(cx, shunt, far, &chargers);
    let is_ground = |nets: &BTreeSet<NetId>| nets.iter().any(|n| power.is_ground(*n));
    if is_ground(&pack) || !is_ground(&node) {
        return None;
    }
    let returns_past = |part: PartId| {
        b.part(part).pins.iter().any(|pin| {
            cx.pins().what(*pin) == Some(PinUse::Ground)
                && b.pin(*pin).net.is_some_and(|n| pack.contains(&n))
        })
    };
    let holds = |class: PartClass| class == PartClass::Battery || class.is_connector();
    parts_on(cx, &pack, &holds).into_iter().find_map(|battery| {
        let others = part_nets(b, battery)
            .into_iter()
            .filter(|n| !pack.contains(n) && !power.is_ground(*n));
        let positive: BTreeSet<NetId> = others
            .flat_map(|n| supply_path(cx, shunt, n, &chargers))
            .collect();
        let (charger, _) = *chargers.iter().find(|(_, net)| positive.contains(net))?;
        let load = load_on(cx, &positive, charger)?;
        if returns_past(charger) || returns_past(load) {
            return None;
        }
        Some(BothWays::Battery {
            battery,
            charger,
            load,
            charge: near,
        })
    })
}

/// Whether a transistor from a rail and one to ground meet at the net, the one to ground straight or over a shunt
fn is_half_bridge(cx: &Ctx, net: NetId) -> bool {
    let power = cx.power();
    let max_shunt = cx.param(&META, "max_shunt");
    let small = |edge: &Edge| match edge.element {
        Element::Resistor(Some(ohms)) if ohms < max_shunt => Some(0.0),
        _ => None,
    };
    let ends: Vec<NetId> = cx
        .conduction()
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Transistor { .. }))
        .map(|e| e.far(net))
        .collect();
    let to_ground = |end: &NetId| {
        joined(cx, *end, 0.0, false, &small)
            .into_keys()
            .any(|n| power.is_ground(n))
    };
    !power.is_power_net(net)
        && ends.iter().any(|n| power.is_rail(*n))
        && ends.iter().any(|n| !power.is_rail(*n) && to_ground(n))
}

/// A shunt between a half bridge and a motor that another half bridge drives too
fn motor_phase(cx: &Ctx, shunt: &Shunt, near: NetId, far: NetId) -> Option<BothWays> {
    let b = cx.board();
    if !is_half_bridge(cx, near) || cx.power().is_power_net(far) {
        return None;
    }
    net_pins(b, far)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part) == PartClass::Motor)
        .find(|motor| {
            part_nets(b, *motor)
                .into_iter()
                .filter(|n| *n != far)
                .any(|n| {
                    let behind = shunts(cx, cx.param(&META, "max_shunt"))
                        .into_iter()
                        .filter(|(part, ..)| !shunt.parts.contains(part))
                        .filter(|(_, p, q)| *p == n || *q == n)
                        .map(|(_, p, q)| if p == n { q } else { p });
                    std::iter::once(n)
                        .chain(behind)
                        .any(|n| is_half_bridge(cx, n))
                })
        })
        .map(BothWays::Motor)
}

fn finding(cx: &Ctx, shunt: &Shunt, reader: &Reader, both: &BothWays) -> Finding {
    let b = cx.board();
    let name = |part: PartId| &b.part(part).designator;
    let who = name(reader.part);
    let parts = designators(cx, shunt.parts.iter().copied());
    let (flow, related) = match both {
        BothWays::Stated(net) => (
            format!(
                "the project states that the current of {} flows both ways: one direction reads as zero",
                b.net(*net).name
            ),
            Vec::new(),
        ),
        BothWays::Battery {
            battery,
            charger,
            load,
            charge,
        } => (
            format!(
                "{} charges {} through it and {} loads the battery: the {} current reads as zero",
                name(*charger),
                name(*battery),
                name(*load),
                if reader.rises == Some(*charge) {
                    "discharge"
                } else {
                    "charge"
                }
            ),
            vec![*battery, *charger, *load],
        ),
        BothWays::Motor(motor) => (
            format!(
                "it is in a phase of {}, which two half bridges drive: one direction reads as zero",
                name(*motor)
            ),
            vec![*motor],
        ),
    };
    let mut f = cx
        .finding(&META)
        .parts(shunt.parts.iter().copied())
        .part(reader.part)
        .related_pins(reader.pins.iter().copied())
        .related_parts(related)
        .related_nets([shunt.nets.0, shunt.nets.1])
        .message(format!(
            "{who} reads the current of {parts} in one direction only, as {}, but {flow}",
            reader.why
        ));
    if let Some(doc) = &reader.doc {
        f = f.fact(
            format!("{who} directions"),
            1,
            Provenance::Datasheet { doc: doc.clone() },
        );
    }
    if let BothWays::Stated(net) = both {
        let net = &b.net(*net).name;
        f = f.fact(
            format!("{net} bidirectional"),
            true,
            Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.bidirectional", toml_key(primary_name(net))),
            },
        );
    }
    f.fix("a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped")
        .build()
}

inventory::submit!(Registered(&Ana27));

#[cfg(test)]
mod tests {
    #[test]
    fn battery_current_in_one_direction() {
        // BT1 is charged by U1 and loaded by U2, through R1 in its supply lead (U3, an INA180 without a reference) and R2
        // in its return (U4, an INA181 with REF on ground). Right, on BT2: R3 with the reference of U7 at half the
        // supply, R4 with two INA180 the opposite way round (U8, U9), and R5, which only the load is behind (U10)
        let found = crate::testing::fingerprints(&super::Ana27, "ana-27_battery_shunt");
        assert_eq!(
            found,
            ["ANA-27:part R1|part U3", "ANA-27:part R2|part U4"],
            "{found:?}"
        );
    }

    /// The names of the pins tell of a reference on ground, an op-amp and an ADC: only `one_way_sense` is part data
    #[test]
    fn runs_without_part_data() {
        assert!(!super::META.needs.contains(&crate::meta::Need::PartDb));
    }

    #[test]
    fn stated_direction() {
        // All shunts are to ground. The project states both ways for the nets of R1 (ADC of U1 straight on it), R2
        // (op-amp U2 on a single supply) and R5 (ADC with a bias resistor to the rail), one way for that of R3, and
        // nothing for that of R4
        let found = crate::testing::fingerprints(&super::Ana27, "ana-27_stated_direction");
        assert_eq!(
            found,
            ["ANA-27:part R1|part U1", "ANA-27:part R2|part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn motor_on_a_full_bridge() {
        // R1 is in a phase of M1, which Q1 to Q4 drive at both ends; right: R2 in the lead of M2, whose other end is on
        // ground
        let found = crate::testing::fingerprints(&super::Ana27, "ana-27_motor_phase");
        assert_eq!(found, ["ANA-27:part R1|part U1"], "{found:?}");
    }
}
