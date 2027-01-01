//! `DRV-22` Parallel LEDs share one resistor

use super::designators;
use super::drv_17::current_limit;
use super::drv_18::{diodes, forward, is_led, led_colour};
use super::drv_gate::volts;
use crate::losses::{Stated, about, net_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv22;

static META: CheckMeta = CheckMeta {
    id: "DRV-22",
    category: "DRV",
    severity: Severity::Suggestion,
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
    overlaps: &["DRV-17"],
    params: &[Param {
        name: "warn_current",
        default: 0.1,
        unit: "A",
        doc: "the shared current from which the finding is a warning: an LED that takes most of it may overheat",
        choices: &[],
    }],
};

/// Most parts followed from a group of LEDs to what sets their current
const PARTS_MAX: usize = 16;

/// LEDs in series, from the anode of the first to the cathode of the last
struct LedString {
    leds: Vec<Edge>,
    top: NetId,
    bottom: NetId,
}

/// The strings between the same two nets, the same way round
struct Group {
    strings: Vec<LedString>,
    top: NetId,
    bottom: NetId,
    parts: BTreeSet<PartId>,
}

/// What sets the current of a group
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Limit {
    Resistors(BTreeSet<PartId>),
    /// An IC with a current output or sink
    Source(PartId),
}

/// What lies on one side of a group
#[derive(Default)]
struct Way {
    limit: Option<Limit>,
    /// The net behind the resistor, or the rail or ground where the way ends without one
    end: Option<NetId>,
    /// The other groups it goes through
    through: BTreeSet<usize>,
}

/// Groups in series that one part sets the current of
struct Shared {
    groups: BTreeSet<usize>,
    limit: Limit,
    /// The nets above and below, where they are known
    ends: Option<(NetId, NetId)>,
}

impl Check for Drv22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The LEDs and strings of LEDs between the same two nets, the same way round, whose current one resistor or one
    /// current output sets. LEDs without any limit are `DRV-17`'s; the matched LEDs of one package are left out
    /// unless they differ in colour.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let groups = groups(cx);
        let mut shared: Vec<Shared> = Vec::new();
        for (i, group) in groups.iter().enumerate() {
            if !unequal(cx, group) {
                continue;
            }
            let up = way(cx, &groups, i, Side::Up);
            let down = way(cx, &groups, i, Side::Down);
            // With a resistor on both sides the two add up, and either of them is the shared one
            let Some(limit) = up.limit.clone().or_else(|| down.limit.clone()) else {
                continue;
            };
            let one_limit = up.limit.is_none() || down.limit.is_none();
            let mut found = Shared {
                groups: BTreeSet::from([i]),
                limit,
                ends: up.end.zip(down.end).filter(|_| one_limit),
            };
            let passed = up.through.iter().chain(&down.through).copied();
            found
                .groups
                .extend(passed.filter(|g| unequal(cx, &groups[*g])));
            shared.retain(|other| {
                let same = !other.groups.is_disjoint(&found.groups);
                if same {
                    found.groups.extend(&other.groups);
                }
                !same
            });
            shared.push(found);
        }
        shared.iter().map(|s| report(cx, &groups, s)).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// From the anodes towards the supply
    Up,
    /// From the cathodes towards the ground
    Down,
}

/// Whether a net carries a group's current on, apart from rails, grounds and switching nodes
fn is_inside(cx: &Ctx, net: NetId) -> bool {
    !cx.power().is_power_net(net) && !cx.power().switching_nodes.contains(&net)
}

/// The fitted pins on a net that may carry current: no capacitor, no test point, no input
fn carriers(cx: &Ctx, net: NetId) -> Vec<PinId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|p| {
            let part = b.pin(*p).part;
            let class = cx.classes().get(part);
            cx.fitted(part)
                && !class.is_capacitor()
                && class != PartClass::TestPoint
                && !(class.is_ic()
                    && !current_limit(cx, part)
                    && cx.pins().drive(*p) == Some(Drive::Input))
        })
        .collect()
}

/// The LED that follows in series: the only other part on the net between them
fn next_led(cx: &Ctx, led: &Edge, side: Side) -> Option<Edge> {
    let net = if side == Side::Up { led.a } else { led.b };
    if !is_inside(cx, net) {
        return None;
    }
    let mut others = cx
        .conduction()
        .edges_at(net)
        .filter(|e| *e != led && !matches!(e.element, Element::Capacitor(_)));
    let (Some(next), None) = (others.next(), others.next()) else {
        return None;
    };
    let joins = net == if side == Side::Up { next.b } else { next.a };
    let b = cx.board();
    let alone = carriers(cx, net)
        .iter()
        .all(|p| [led.part, next.part].contains(&b.pin(*p).part));
    (joins && alone && is_led(cx, next)).then_some(*next)
}

fn strings(cx: &Ctx) -> Vec<LedString> {
    let mut done: BTreeSet<(PinId, PinId)> = BTreeSet::new();
    let mut out = Vec::new();
    for led in cx.conduction().edges.iter().filter(|e| is_led(cx, e)) {
        if !done.insert(led.pins) {
            continue;
        }
        let mut leds = vec![*led];
        let mut first = *led;
        while let Some(next) = next_led(cx, &first, Side::Up).filter(|n| done.insert(n.pins)) {
            leds.insert(0, next);
            first = next;
        }
        let mut last = *led;
        while let Some(next) = next_led(cx, &last, Side::Down).filter(|n| done.insert(n.pins)) {
            leds.push(next);
            last = next;
        }
        out.push(LedString {
            leds,
            top: first.a,
            bottom: last.b,
        });
    }
    out
}

fn groups(cx: &Ctx) -> Vec<Group> {
    let mut by_nets: BTreeMap<(NetId, NetId), Vec<LedString>> = BTreeMap::new();
    for string in strings(cx) {
        by_nets
            .entry((string.top, string.bottom))
            .or_default()
            .push(string);
    }
    by_nets
        .into_iter()
        .map(|((top, bottom), strings)| Group {
            parts: strings
                .iter()
                .flat_map(|s| &s.leds)
                .map(|e| e.part)
                .collect(),
            strings,
            top,
            bottom,
        })
        .collect()
}

/// Whether a group has several strings that do not share the current evenly by design: LEDs of several packages, or
/// LEDs of one package that differ in colour
fn unequal(cx: &Ctx, group: &Group) -> bool {
    if group.strings.len() < 2 {
        return false;
    }
    let colours: BTreeSet<&str> = group
        .strings
        .iter()
        .flat_map(|s| &s.leds)
        .filter_map(|led| led_colour(cx, led).map(|(_, forward)| forward))
        .collect();
    group.parts.len() > 1 || colours.len() > 1
}

/// Follows the current of a group on one side to the first resistor or current source, through other groups,
/// transistors, fuses and ferrites. Where the current branches, nothing is known.
fn way(cx: &Ctx, groups: &[Group], start: usize, side: Side) -> Way {
    let b = cx.board();
    let end_of = |g: &Group| if side == Side::Up { g.top } else { g.bottom };
    let begin_of = |g: &Group| if side == Side::Up { g.bottom } else { g.top };
    let mut way = Way::default();
    let mut net = end_of(&groups[start]);
    let mut from = groups[start].parts.clone();
    let mut seen = BTreeSet::from([net]);
    for _ in 0..PARTS_MAX {
        if cx.power().is_power_net(net) {
            way.end = Some(net);
            return way;
        }
        if !is_inside(cx, net) {
            return way;
        }
        let parts: BTreeSet<PartId> = carriers(cx, net)
            .iter()
            .map(|p| b.pin(*p).part)
            .filter(|p| !from.contains(p))
            .collect();
        let source = parts
            .iter()
            .find(|p| cx.classes().get(**p).is_ic() && current_limit(cx, **p));
        if let Some(source) = source {
            way.limit = Some(Limit::Source(*source));
            return way;
        }
        let in_series = (0..groups.len())
            .find(|g| *g != start && begin_of(&groups[*g]) == net && groups[*g].parts == parts);
        let (far, passed) = if let Some(g) = in_series {
            way.through.insert(g);
            (end_of(&groups[g]), parts)
        } else {
            let Some((far, resistive)) = step(cx, net, &parts) else {
                return way;
            };
            if resistive {
                way.limit = Some(Limit::Resistors(parts));
                way.end = Some(far);
                return way;
            }
            (far, parts)
        };
        if !seen.insert(far) {
            return way;
        }
        (net, from) = (far, passed);
    }
    way
}

/// Where the parts on a net lead, when all of them carry current to one other net, and whether they are resistors
fn step(cx: &Ctx, net: NetId, parts: &BTreeSet<PartId>) -> Option<(NetId, bool)> {
    let steps: Vec<&Edge> = cx
        .conduction()
        .edges_at(net)
        .filter(|e| parts.contains(&e.part))
        .filter(|e| {
            matches!(
                e.element,
                Element::Resistor(_)
                    | Element::Ferrite
                    | Element::Short
                    | Element::Fuse
                    | Element::Switch
                    | Element::Transistor { .. }
            )
        })
        .collect();
    let far: BTreeSet<NetId> = steps.iter().map(|e| e.far(net)).collect();
    let stepped: BTreeSet<PartId> = steps.iter().map(|e| e.part).collect();
    let resistors = steps
        .iter()
        .filter(|e| match e.element {
            Element::Resistor(ohms) => ohms.is_none_or(|ohms| ohms > 0.0),
            _ => false,
        })
        .count();
    if far.len() != 1 || stepped != *parts || (resistors != 0 && resistors != steps.len()) {
        return None;
    }
    Some((*far.first()?, resistors > 0))
}

/// The current a group shares
enum Current {
    /// What the project states for a net of the LEDs
    Stated(Stated),
    /// What the resistors let through, with how it was computed
    Computed { amperes: f64, how: String },
}

impl Current {
    fn amperes(&self) -> f64 {
        match self {
            Current::Stated(stated) => stated.amperes,
            Current::Computed { amperes, .. } => *amperes,
        }
    }
}

/// The current the LEDs share: what the project states for a net of theirs, else what the resistors let through
/// between two known voltages
fn current(cx: &Ctx, groups: &[Group], shared: &Shared) -> Option<Current> {
    let nets = shared
        .groups
        .iter()
        .flat_map(|g| [groups[*g].top, groups[*g].bottom])
        .filter(|n| is_inside(cx, *n));
    let stated = nets
        .filter_map(|n| net_current(cx, n))
        .max_by(|a, b| a.amperes.total_cmp(&b.amperes));
    if let Some(stated) = stated {
        return Some(Current::Stated(stated));
    }
    let Limit::Resistors(resistors) = &shared.limit else {
        return None;
    };
    let (high, low) = shared.ends?;
    let mut members = shared.groups.iter();
    let (Some(only), None) = (members.next(), members.next()) else {
        return None;
    };
    let conductance: f64 = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| resistors.contains(&e.part))
        .map(|e| match e.element {
            Element::Resistor(Some(ohms)) if ohms > 0.0 => Some(ohms.recip()),
            _ => None,
        })
        .sum::<Option<f64>>()?;
    // The string that lights first takes the current
    let drops: Vec<f64> = groups[*only]
        .strings
        .iter()
        .map(|s| {
            s.leds
                .iter()
                .map(|led| forward(cx, led).map(|f| f.volts))
                .sum::<Option<f64>>()
        })
        .collect::<Option<_>>()?;
    let lowest = drops.into_iter().min_by(f64::total_cmp)?;
    let across = volts(cx, high)?.max - volts(cx, low)?.min;
    let amperes = (across - lowest) * conductance;
    (amperes > 0.0).then(|| Current::Computed {
        amperes,
        how: format!(
            "{} ({} across the LEDs and {})",
            about(amperes, Unit::Ampere),
            format_si(across, Unit::Volt),
            designators(cx, resistors.iter().copied())
        ),
    })
}

fn report(cx: &Ctx, groups: &[Group], shared: &Shared) -> Finding {
    let in_series = || shared.groups.iter().map(|g| &groups[*g]);
    let parts: BTreeSet<PartId> = in_series().flat_map(|g| g.parts.iter().copied()).collect();
    let strings = in_series()
        .flat_map(|g| &g.strings)
        .any(|s| s.leds.len() > 1);
    let (limit, own) = match &shared.limit {
        Limit::Resistors(resistors) => (
            format!(
                "share {} side by side",
                designators(cx, resistors.iter().copied())
            ),
            resistors.iter().copied().collect::<Vec<_>>(),
        ),
        Limit::Source(source) => (
            format!(
                "share the one current of {} side by side",
                cx.board().part(*source).designator
            ),
            vec![*source],
        ),
    };
    let mut finding = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .related_parts(own)
        .related_nets(in_series().flat_map(|g| [g.top, g.bottom]))
        .message(format!(
            "{} {limit}: the {} with the lowest forward voltage takes most of the current and is the brightest and the hottest",
            designators(cx, parts.iter().copied()),
            if strings { "string" } else { "LED" }
        ));
    for led in in_series().flat_map(|g| &g.strings).flat_map(|s| &s.leds) {
        // Other LEDs of the package may be in a group of their own
        if diodes(cx, led.part) > 1 {
            finding = finding.pins([led.pins.0, led.pins.1]);
        }
    }
    if let Some(current) = current(cx, groups, shared) {
        finding = match &current {
            Current::Stated(stated) => stated.state(cx, finding),
            Current::Computed { amperes, how } => finding
                .fact(
                    "shared current",
                    how.clone(),
                    Provenance::Derived {
                        rule: "what the resistor lets through at the lowest forward voltage"
                            .to_owned(),
                    },
                )
                .input("shared current", format!("{amperes:.2e}")),
        };
        if current.amperes() >= cx.param(&META, "warn_current") {
            finding = finding.severity(Severity::Warning).fact(
                "warn_current",
                cx.param(&META, "warn_current"),
                cx.param_source(&META, "warn_current"),
            );
        }
    }
    finding
        .fix("a resistor of its own for each LED or string, or the LEDs in series from a higher voltage")
        .build()
}

inventory::submit!(Registered(&Drv22));

#[cfg(test)]
mod tests {
    use super::Drv22;
    use crate::meta::Severity;
    use crate::testing::{fingerprints, netlist};
    use crate::{RunOptions, run_with};

    #[test]
    fn leds_behind_one_resistor() {
        // D1 and D2 behind R1; D3 with D4 and D5 with D6 two strings behind R2; D7, D8 and D9 at the output of U1;
        // D10 to D13 two pairs in series behind R3. Right or not judged: D14 and D15 with a resistor each, D16 and D17
        // the opposite way round, D18 and D19 without any limit (DRV-17), D20 alone, D21 and D22 switched one by one
        let found = fingerprints(&Drv22, "drv-22_parallel_leds");
        assert_eq!(
            found,
            [
                "DRV-22:part D10|part D11|part D12|part D13",
                "DRV-22:part D1|part D2",
                "DRV-22:part D3|part D4|part D5|part D6",
                "DRV-22:part D7|part D8|part D9",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_large_shared_current_is_a_warning() {
        let pins: &[(&str, &str, &str)] = &[("K", "passive", "GND"), ("A", "passive", "LEDS")];
        let severity = |ohms: &str| {
            let design = netlist(&[
                ("D1", "Device:LED", "red", pins),
                ("D2", "Device:LED", "red", pins),
                (
                    "R1",
                    "Device:R",
                    ohms,
                    &[("~", "passive", "+5V"), ("~", "passive", "LEDS")],
                ),
            ]);
            let report = run_with(&[&Drv22], &design, &RunOptions::default()).unwrap();
            report
                .findings
                .iter()
                .map(|f| f.severity())
                .collect::<Vec<_>>()
        };
        assert_eq!(severity("330"), [Severity::Suggestion]);
        assert_eq!(severity("10"), [Severity::Warning]);
    }
}
