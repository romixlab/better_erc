//! `DRV-25` Relay contact loaded beyond what it is rated for

use super::drv_24::{Load, joins, loads};
use super::drv_26::arcs_at;
use super::drv_gate::volts;
use super::relay_coil::coil_pins;
use super::relay_contacts::{poles, resistor_current};
use super::suppressors;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, assumed, datasheet};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{ContactLoad, Figure, LoadKind};
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv25;

static META: CheckMeta = CheckMeta {
    id: "DRV-25",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "inductive_share",
            default: 0.4,
            unit: "",
            doc: "the share of its resistive rating that a contact may switch of an inductive load, where the datasheet has no inductive rating",
            choices: &[],
        },
        Param {
            name: "motor_share",
            default: 0.2,
            unit: "",
            doc: "the same for a motor",
            choices: &[],
        },
        Param {
            name: "lamp_share",
            default: 0.1,
            unit: "",
            doc: "the same for a filament lamp",
            choices: &[],
        },
    ],
};

/// What one contact switches, as far as it is known
struct Switched {
    relay: PartId,
    /// The side of the load, and the other side of the contact
    load: NetId,
    other: NetId,
    volts: Option<f64>,
    current: Option<Stated>,
    /// The kind of the load, with the part or the project key that says so
    kind: Option<(LoadKind, Provenance)>,
    /// The parts that take the current
    parts: BTreeSet<PartId>,
}

/// What is wrong with a contact
struct Fault {
    /// The worst comes first
    severity: Option<Severity>,
    message: String,
    /// The figure it rests on, with its name
    limit: Option<(&'static str, String, Provenance)>,
    fix: &'static str,
}

impl Check for Drv25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The contacts of relays whose contact ratings are in the part data, each against the voltage, the stated current
    /// and the kind of its load. The first thing that is wrong with a contact is its finding: above its ratings, above
    /// the share for its kind of load, below its smallest current, outside of every rating, or no suppressor.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = BTreeMap::new();
        for relay in cx.view().fitted_components() {
            if cx.classes().get(relay) != PartClass::Relay {
                continue;
            }
            for pole in poles(cx, relay) {
                let net = |pin| cx.board().pin(pin).net;
                let Some(common) = net(pole.common) else {
                    continue;
                };
                for throw in pole.throws.iter().filter_map(|t| net(*t)) {
                    let Some(switched) = switched(cx, relay, common, throw) else {
                        continue;
                    };
                    // Two contacts of one relay on one load say the same
                    if let Some(fault) = fault(cx, &switched) {
                        out.entry((relay, switched.load))
                            .or_insert_with(|| finding(cx, &switched, fault));
                    }
                }
            }
        }
        out.into_values().collect()
    }
}

/// The two sides of a contact and its load. `None` for a contact that is not connected on both sides, or that joins a
/// supply to ground (`DRV-26`, `SHORT-4`).
fn switched(cx: &Ctx, relay: PartId, common: NetId, throw: NetId) -> Option<Switched> {
    let power = cx.power();
    let in_use = |net: NetId| {
        net_pins(cx.board(), net).any(|p| {
            let part = cx.board().pin(p).part;
            part != relay && cx.fitted(part)
        })
    };
    if common == throw || !in_use(common) || !in_use(throw) {
        return None;
    }
    let (common_end, throw_end) = (end(cx, common), end(cx, throw));
    let (load, other) = match (power.is_power_net(common), power.is_power_net(throw)) {
        (false, true) => (common, throw),
        (true, false) => (throw, common),
        (true, true) if power.is_ground(common) || power.is_ground(throw) => return None,
        (true, true) => (throw, common),
        (false, false) if throw_end.is_some() && common_end.is_none() => (common, throw),
        (false, false) => (throw, common),
    };
    let parts: BTreeSet<PartId> = loads(cx, load)
        .into_iter()
        .filter_map(|l| match l {
            Load::Motor(part) => Some(part),
            Load::Connector(_) => None,
        })
        .chain(relay_coils(cx, load, relay))
        .collect();
    Some(Switched {
        relay,
        load,
        other,
        volts: contact_volts(cx, load, other),
        current: current(cx, load, other),
        kind: kind(cx, load, &parts),
        parts,
    })
}

/// The rail or ground that a net is, or that is behind one short, fuse, ferrite or shunt
fn end(cx: &Ctx, net: NetId) -> Option<NetId> {
    let power = cx.power();
    if power.is_power_net(net) {
        return Some(net);
    }
    cx.conduction()
        .edges_at(net)
        .filter(|e| joins(e))
        .map(|e| e.far(net))
        .find(|far| power.is_power_net(*far))
}

/// The relays, other than the one that switches, whose coil is on a net
fn relay_coils(cx: &Ctx, net: NetId, except: PartId) -> Vec<PartId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|pin| {
            let part = b.pin(*pin).part;
            part != except
                && cx.fitted(part)
                && cx.classes().get(part) == PartClass::Relay
                && coil_pins(cx, part).is_some_and(|coil| coil.contains(pin))
        })
        .map(|pin| b.pin(pin).part)
        .collect()
}

/// The DC voltage across the open contact: of the supply on its other side, or with ground there, the highest supply
/// that the load hangs on
fn contact_volts(cx: &Ctx, load: NetId, other: NetId) -> Option<f64> {
    let b = cx.board();
    let power = cx.power();
    let source = end(cx, other)?;
    let highest = |nets: BTreeSet<NetId>| -> Option<f64> {
        let all: Option<Vec<f64>> = nets
            .into_iter()
            .map(|n| volts(cx, n).map(|v| v.nominal.abs()))
            .collect();
        all?.into_iter().reduce(f64::max)
    };
    if !power.is_ground(source) {
        return highest(BTreeSet::from([source]));
    }
    let far = net_pins(b, load)
        .map(|p| b.pin(p).part)
        .filter(|part| {
            let class = cx.classes().get(*part);
            let takes_load = class.is_resistor()
                || matches!(
                    class,
                    PartClass::Motor | PartClass::Solenoid | PartClass::Relay
                );
            cx.fitted(*part) && takes_load
        })
        .flat_map(|part| b.part(part).pins.iter().filter_map(|p| b.pin(*p).net))
        .filter(|n| power.is_rail(*n))
        .collect();
    highest(far)
}

/// The current stated for the net of the load, else the smaller one of two supplies on both sides: the current of one
/// supply alone may be that of everything on it
fn current(cx: &Ctx, load: NetId, other: NetId) -> Option<Stated> {
    let of = |net: NetId| Stated::largest(cx, &BTreeSet::from([net]));
    if !cx.power().is_power_net(load) {
        return of(load);
    }
    let (a, b) = (of(load)?, of(other)?);
    Some(if a.amperes <= b.amperes { a } else { b })
}

/// The kind of load: as the project states it for the net, else by the parts when they are all of one kind
fn kind(cx: &Ctx, load: NetId, parts: &BTreeSet<PartId>) -> Option<(LoadKind, Provenance)> {
    if let Some(kind) = cx.project_net(load).and_then(|facts| facts.load) {
        let name = &cx.board().net(load).name;
        let key = crate::project_file::nets::toml_key(erc_model::system::primary_name(name));
        return Some((kind, cx.config().source(&format!("nets.{key}.load"))));
    }
    let of = |part: &PartId| match cx.classes().get(*part) {
        PartClass::Motor => LoadKind::Motor,
        _ => LoadKind::Inductive,
    };
    let kinds: BTreeSet<LoadKind> = parts.iter().map(of).collect();
    let kind = kinds.first().copied().filter(|_| kinds.len() == 1)?;
    Some((
        kind,
        Provenance::Derived {
            rule: "kind of load from the class of the part".into(),
        },
    ))
}

fn words(kind: LoadKind) -> &'static str {
    match kind {
        LoadKind::Resistive => "a resistive load",
        LoadKind::Inductive => "an inductive load",
        LoadKind::Motor => "a motor",
        LoadKind::Lamp => "a filament lamp",
    }
}

fn fault(cx: &Ctx, switched: &Switched) -> Option<Fault> {
    let data = &cx.part_data().get(switched.relay)?.data;
    above_limits(switched, &data.figures)
        .or_else(|| above_rating(cx, switched, &data.figures, &data.contact_loads))
        .or_else(|| below_minimum(cx, switched, &data.figures))
        .or_else(|| unsuppressed(cx, switched))
}

const LARGER: &str = "a relay whose contact is rated for this load at this DC voltage, or a MOSFET";

/// Above the largest voltage, current or power that the contact may switch
fn above_limits(switched: &Switched, figures: &BTreeMap<String, Figure>) -> Option<Fault> {
    let amperes = switched.current.as_ref().map(|c| c.amperes);
    let watts = switched.volts.zip(amperes).map(|(v, a)| v * a);
    let checks = [
        (
            "contact_switch_voltage",
            "largest DC voltage",
            switched.volts,
            Unit::Volt,
        ),
        (
            "contact_switch_current",
            "largest current",
            amperes,
            Unit::Ampere,
        ),
        (
            "contact_switch_power",
            "largest DC power",
            watts,
            Unit::Watt,
        ),
    ];
    checks.into_iter().find_map(|(key, name, value, unit)| {
        let (figure, value) = (figures.get(key)?, value?);
        let most = figure.max.filter(|most| value > *most)?;
        let most = format_si(most, unit);
        Some(Fault {
            severity: Some(Severity::Error),
            message: format!(
                "switches {}, above the {most} its contacts are rated for",
                about(value, unit)
            ),
            limit: Some((name, format!("{most} ({})", figure.doc), datasheet(figure))),
            fix: LARGER,
        })
    })
}

/// Above the rating for the kind of load, or above its share of the resistive rating where the datasheet has none for
/// the kind. A current below a rating at a lower voltage only, or above one at a higher voltage only, is not decided.
fn above_rating(
    cx: &Ctx,
    switched: &Switched,
    figures: &BTreeMap<String, Figure>,
    ratings: &[ContactLoad],
) -> Option<Fault> {
    let amperes = switched.current.as_ref()?.amperes;
    let volts = switched.volts?;
    let kind = switched.kind.as_ref().map_or(LoadKind::Resistive, |k| k.0);
    let of_kind = |kind: LoadKind| ratings.iter().filter(move |r| r.kind == kind);
    if of_kind(kind).next().is_some() {
        if of_kind(kind).any(|r| r.volts >= volts && r.amperes >= amperes) {
            return None;
        }
        // No lighter load than this one is rated
        let above = of_kind(kind)
            .filter(|r| volts >= r.volts && amperes > r.amperes)
            .max_by(|a, b| a.amperes.total_cmp(&b.amperes));
        let nearest =
            above.or_else(|| of_kind(kind).max_by(|a, b| a.amperes.total_cmp(&b.amperes)))?;
        let rated = format!(
            "{} at {}",
            format_si(nearest.amperes, Unit::Ampere),
            format_si(nearest.volts, Unit::Volt)
        );
        let load = match &switched.kind {
            Some((kind, _)) => format!(" of {}", words(*kind)),
            None => String::new(),
        };
        return Some(Fault {
            severity: above.map(|_| Severity::Error),
            message: format!(
                "switches {} at {}{load}, {} {rated}",
                about(amperes, Unit::Ampere),
                about(volts, Unit::Volt),
                if above.is_some() {
                    "above the contact rating of"
                } else {
                    "which no contact rating covers: the nearest one is"
                },
            ),
            limit: Some((
                "contact rating",
                format!("{rated} ({})", nearest.doc),
                Provenance::Datasheet {
                    doc: nearest.doc.clone(),
                },
            )),
            fix: LARGER,
        });
    }
    let param = match kind {
        LoadKind::Resistive => return None,
        LoadKind::Inductive => "inductive_share",
        LoadKind::Motor => "motor_share",
        LoadKind::Lamp => "lamp_share",
    };
    let (resistive, doc) = resistive_rating(volts, figures, ratings)?;
    let share = cx.param(&META, param);
    let most = resistive * share;
    (amperes > most).then(|| Fault {
        severity: Some(Severity::Warning),
        message: format!(
            "switches {} of {}, above {}, {share} of its resistive rating of {}: its datasheet has no rating for such a load",
            about(amperes, Unit::Ampere),
            words(kind),
            about(most, Unit::Ampere),
            about(resistive, Unit::Ampere),
        ),
        limit: Some((
            "share of the resistive rating",
            format!("{share} of {} ({doc})", about(resistive, Unit::Ampere)),
            assumed(cx, &META, param),
        )),
        fix: LARGER,
    })
}

/// The current that the contact may switch of a resistive load at a voltage: by a rating at that voltage or a higher
/// one, else by the largest current and the largest power
fn resistive_rating<'d>(
    volts: f64,
    figures: &'d BTreeMap<String, Figure>,
    ratings: &'d [ContactLoad],
) -> Option<(f64, &'d str)> {
    let rated = ratings
        .iter()
        .filter(|r| r.kind == LoadKind::Resistive && r.volts >= volts)
        .max_by(|a, b| a.amperes.total_cmp(&b.amperes));
    if let Some(rated) = rated {
        return Some((rated.amperes, &rated.doc));
    }
    let current = figures.get("contact_switch_current")?;
    let power = figures.get("contact_switch_power")?;
    let by_power = power.max? / volts;
    let by_current = current.max?;
    Some(if by_power < by_current {
        (by_power, &power.doc)
    } else {
        (by_current, &current.doc)
    })
}

/// Below the smallest current that the contact switches reliably: by the stated current, or by the resistors that alone
/// are on the net. The datasheet's smallest load is a current at a voltage. Above that voltage a smaller current may do,
/// so there, and at an unknown voltage, the contact is a candidate.
fn below_minimum(
    cx: &Ctx,
    switched: &Switched,
    figures: &BTreeMap<String, Figure>,
) -> Option<Fault> {
    let figure = figures.get("contact_current_min")?;
    let least = figure.min?;
    let amperes = match &switched.current {
        Some(stated) => stated.amperes,
        None => {
            let itself = BTreeSet::from([switched.relay]);
            resistor_current(cx, switched.load, switched.volts?, &itself, false)?
        }
    };
    // A net where nothing takes current tells nothing about the load
    if amperes <= 0.0 || amperes >= least {
        return None;
    }
    let least = format_si(least, Unit::Ampere);
    let lowest = figures.get("contact_voltage_min").and_then(|f| f.min);
    let above = lowest.filter(|lowest| switched.volts.is_none_or(|volts| volts > *lowest));
    let message = match above {
        Some(lowest) => format!(
            "switches {}, below the {least} that its datasheet gives at {}: with too little current the resistance of the contacts rises with time, unless a higher voltage makes up for it",
            about(amperes, Unit::Ampere),
            format_si(lowest, Unit::Volt)
        ),
        None => format!(
            "switches {}, below the {least} that its contacts need: too little to clean them, so their resistance rises with time",
            about(amperes, Unit::Ampere)
        ),
    };
    Some(Fault {
        severity: above.is_none().then_some(Severity::Warning),
        message,
        limit: Some((
            "smallest contact current",
            format!("{least} ({})", figure.doc),
            datasheet(figure),
        )),
        fix: "a signal relay with gold-plated contacts, or a load resistor that draws the smallest current",
    })
}

/// A coil or a motor that nothing takes the kick of when the contact opens: no diode, TVS or RC from its net to the
/// other side of the contact, a supply or ground. The arc of a contact between a supply and ground is `DRV-26`'s.
fn unsuppressed(cx: &Ctx, switched: &Switched) -> Option<Fault> {
    let power = cx.power();
    let (kind, _) = switched.kind.as_ref()?;
    if !matches!(kind, LoadKind::Inductive | LoadKind::Motor)
        || power.is_power_net(switched.load)
        || arcs_at(cx, switched.relay, switched.load)
    {
        return None;
    }
    let mut targets = BTreeSet::from([switched.other]);
    targets.extend(power.rails.keys().copied());
    targets.extend(power.grounds.keys().copied());
    // Both ends of a load between two contacts of the relay
    for part in &switched.parts {
        let pins = cx.board().part(*part).pins.iter();
        targets.extend(pins.filter_map(|p| cx.board().pin(*p).net));
    }
    targets.remove(&switched.load);
    let is_clamped = targets
        .iter()
        .any(|t| !suppressors(cx, switched.load, *t).is_empty());
    (!is_clamped).then(|| Fault {
        severity: None,
        message: format!(
            "opens the current of {} with no diode, TVS or RC across the load or the contact: the arc wears the contact",
            words(*kind)
        ),
        limit: None,
        fix: "a diode or a TVS across the load at DC, or an RC across the contact",
    })
}

fn finding(cx: &Ctx, switched: &Switched, fault: Fault) -> Finding {
    let b = cx.board();
    let name = &b.part(switched.relay).designator;
    let load = &b.net(switched.load).name;
    let mut finding: FindingBuilder = cx
        .finding(&META)
        .part(switched.relay)
        .net(switched.load)
        .related_nets([switched.other])
        .related_parts(switched.parts.iter().copied())
        .message(format!("the contact of {name} at {load} {}", fault.message))
        .fix(fault.fix);
    if let Some(volts) = switched.volts {
        finding = finding.input(format!("{load} voltage"), volts);
    }
    if let Some(current) = &switched.current {
        finding = current.state(cx, finding);
    }
    if let Some((kind, source)) = &switched.kind {
        finding = finding.fact(format!("{load} load"), words(*kind), source.clone());
    }
    if let Some((what, value, source)) = fault.limit {
        finding = finding.input(format!("{name} {what}"), &value).fact(
            format!("{name} {what}"),
            value,
            source,
        );
    }
    match fault.severity {
        Some(severity) => finding.severity(severity).build(),
        None => finding.candidate().build(),
    }
}

inventory::submit!(Registered(&Drv25));

#[cfg(test)]
mod tests {
    use super::Drv25;
    use crate::meta::Severity;
    use crate::testing::{netlist, report_with, with_project};
    use crate::{RunOptions, run_with};

    #[test]
    fn contacts_and_their_loads() {
        // K1 switches 5 A of a motor on a 2 A contact, K2 4.5 A of a valve at 30 V where 4 A are rated, K3 2 A of a
        // motor above 0.2 of its 8 A, K4 a 10 kΩ pull-up on a power contact. Candidates: K5 a motor with no diode, K6
        // 9 A at 24 V. Right: K7 the valve of 1 A with a diode, K8 a signal relay at the pull-up, K9 without a stated
        // current
        let sheet = "drv-25_relay_contacts";
        let report = report_with(&Drv25, sheet, &with_project(sheet));
        let mut found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint.as_str(), f.severity))
            .collect();
        found.sort_by_key(|f| f.0);
        assert_eq!(
            found,
            [
                ("DRV-25:net /M1|part K1", Severity::Error),
                ("DRV-25:net /M3|part K3", Severity::Warning),
                ("DRV-25:net /SENSE4|part K4", Severity::Warning),
                ("DRV-25:net /VALVE2|part K2", Severity::Error),
            ]
        );
        let mut candidates: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        candidates.sort_unstable();
        assert_eq!(
            candidates,
            ["DRV-25:net /HEAT6|part K6", "DRV-25:net /M5|part K5"]
        );
    }

    #[test]
    fn a_small_current_at_a_higher_voltage_is_a_candidate() {
        // 100 mA at 5 V is the smallest load of a G5LE. R1 takes less at both supplies
        const P: &str = "passive";
        let counts = |supply: &str, ohms: &str| {
            let design = netlist(&[
                (
                    "K1",
                    "Relay:OWN",
                    "G5LE-14 DC5",
                    &[
                        ("~", P, supply),
                        ("~", P, "/COIL_A"),
                        ("~", P, "/LOAD"),
                        ("~", P, "/SPARE"),
                        ("~", P, "/COIL_B"),
                    ],
                ),
                (
                    "R1",
                    "Device:R",
                    ohms,
                    &[("~", P, "/LOAD"), ("~", P, "GND")],
                ),
                (
                    "J1",
                    "Connector_Generic:Conn_01x02",
                    "Supply",
                    &[("Pin_1", P, supply), ("Pin_2", P, "GND")],
                ),
            ]);
            let report = run_with(&[&Drv25], &design, &RunOptions::default()).unwrap();
            (report.findings.len(), report.candidates.len())
        };
        assert_eq!(counts("+5V", "1k"), (1, 0));
        assert_eq!(counts("+24V", "1k"), (0, 1));
        assert_eq!(counts("+24V", "100"), (0, 0));
    }

    #[test]
    fn a_missing_suppressor_needs_no_voltage() {
        // No rail of the board has a known voltage: contact 4 and 5 of K1 switches M1 with no diode
        const P: &str = "passive";
        let nets = [
            "VCC", "/NC2", "/NC3", "VBAT", "/LOAD", "/NC6", "/NC7", "/NC8", "/NC9", "/NC10",
            "/NC11", "/COIL",
        ];
        let pins: Vec<_> = nets.iter().map(|net| ("~", P, *net)).collect();
        let design = netlist(&[
            ("K1", "Relay:OWN", "EC2-5NU", &pins),
            (
                "M1",
                "Motor:Motor_DC",
                "Motor",
                &[("+", P, "/LOAD"), ("-", P, "GND")],
            ),
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "Supply",
                &[("Pin_1", P, "VBAT"), ("Pin_2", P, "GND")],
            ),
        ]);
        let report = run_with(&[&Drv25], &design, &RunOptions::default()).unwrap();
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        assert_eq!(found, ["DRV-25:net /LOAD|part K1"]);
    }

    #[test]
    fn arcs_of_changeover_contacts_are_told_once() {
        // The motors of K1 to K4 and K9 have no suppressor, and DRV-26 reports their contacts
        let found = crate::testing::fingerprints(&super::Drv25, "drv-26_changeover_contacts");
        assert!(found.is_empty(), "{found:?}");
    }
}
