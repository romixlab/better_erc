//! `IO-19` Slow edge into an input with a rise-time limit

use crate::meta::*;
use crate::pin_data::pin_data;
use crate::text::{designators, pin_list, time};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::PinData;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Io19;

static META: CheckMeta = CheckMeta {
    id: "IO-19",
    category: "IO",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The time in which an RC crosses the middle of its swing, from 30 % to 70 %, in time constants: ln(0.7 / 0.3)
const MIDDLE: f64 = 0.847;
/// The share of the swing that it crosses in that time
const MIDDLE_SHARE: f64 = 0.4;

/// What charges and discharges the capacitors of a net
#[derive(Default)]
struct Line {
    resistors: BTreeSet<PartId>,
    capacitors: BTreeSet<PartId>,
    siemens: f64,
    farads: f64,
    /// The highest voltage a pull-up leads to
    volts: Option<f64>,
    /// Something pulls the net low without a resistor
    low: bool,
    /// Something pulls it high without one
    high: bool,
    /// A resistor leads to another signal
    follows: bool,
}

impl Line {
    /// Seconds from 30 % to 70 % of the swing, when every resistor works the same way: no edge that only resistors
    /// make is faster
    fn seconds(&self) -> f64 {
        MIDDLE * self.farads / self.siemens
    }

    /// Whether the level of the net changes while the board works
    fn moves(&self) -> bool {
        self.low || self.high || self.follows
    }
}

/// The resistors and capacitors of a net whose edges go through them: of a net that an output drives both ways, that
/// leaves the board, or that has a part with an unknown effect, `None`
fn line(cx: &Ctx, net: NetId) -> Option<Line> {
    let b = cx.board();
    let power = cx.power();
    let mut out = Line::default();
    let mut judged = BTreeSet::new();
    for edge in cx.conduction().edges_at(net) {
        let far = edge.far(net);
        match edge.element {
            Element::Resistor(ohms) => {
                let ohms = ohms.filter(|r| *r > 0.0)?;
                out.siemens += 1.0 / ohms;
                out.resistors.insert(edge.part);
                if power.is_rail(far) {
                    let volts = cx.power_tree().volts(far)?;
                    out.volts = Some(out.volts.map_or(volts, |v| v.max(volts)));
                } else if !power.is_ground(far) {
                    out.follows = true;
                }
            }
            Element::Capacitor(farads) if power.is_power_net(far) => {
                out.farads += farads?;
                out.capacitors.insert(edge.part);
            }
            Element::Transistor { .. } | Element::Switch if power.is_ground(far) => out.low = true,
            Element::Transistor { .. } | Element::Switch if power.is_rail(far) => out.high = true,
            // A clamp to a supply carries no edge; a diode to a signal pulls one way
            Element::Diode if power.is_power_net(far) => {}
            Element::Diode if edge.a == net => out.low = true,
            Element::Diode => out.high = true,
            Element::Clamp | Element::Zener | Element::BodyDiode | Element::Inner => {}
            _ => return None,
        }
        judged.insert(edge.part);
    }
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if !cx.fitted(part) || b.pin(pin).no_connect {
            continue;
        }
        let class = cx.classes().get(part);
        match cx.pins().drive(pin) {
            Some(Drive::Input) => {}
            Some(Drive::OpenDrain) => out.low = true,
            Some(Drive::OpenSource) => out.high = true,
            // A gate or base on the net takes the edge, it makes none
            _ if judged.contains(&part) && !class.is_ic() => {}
            _ if class.is_transistor() || class == PartClass::TestPoint => {}
            _ => return None,
        }
    }
    let rc = !out.resistors.is_empty() && !out.capacitors.is_empty() && out.farads > 0.0;
    (rc && !(out.low && out.high)).then_some(out)
}

/// The slowest edge that an input takes at its supply voltage, seconds per volt. With an unknown supply it is the
/// highest limit, and between two rows of the datasheet that of the lower supply, which allows more.
fn rate_max(data: &PinData, supply: Option<f64>) -> Option<f64> {
    let rows = &data.edge_rates;
    let at_supply = supply.and_then(|volts| {
        let row = rows.iter().rev().find(|row| row.from <= volts);
        row.or(rows.first()).map(|row| row.rate)
    });
    data.edge_rate_max
        .or(at_supply)
        .or_else(|| rows.iter().map(|row| row.rate).reduce(f64::max))
}

/// An input whose limit the edge passes
struct Slow {
    pin: PinId,
    /// What the edge takes and what the datasheet allows, as text with their units
    takes: String,
    allowed: String,
    source: Provenance,
}

/// Whether the edge of `line` is too slow for `pin`; `None` where it is not, or where the datasheet gives no limit
fn slow(cx: &Ctx, pin: PinId, line: &Line) -> Option<Slow> {
    let (data, source) = pin_data(cx, pin, |d| {
        d.edge_time_max.is_some() || d.edge_rate_max.is_some() || !d.edge_rates.is_empty()
    })?;
    let seconds = line.seconds();
    let of_time = data
        .edge_time_max
        .filter(|max| seconds > *max)
        .map(|max| (time(seconds), time(max)));
    let of_rate = || {
        let own = cx.pins().get(pin)?.supply.as_ref();
        let own = own.and_then(|s| cx.power_tree().volts(s.value));
        let max = rate_max(data, own)?;
        // The larger swing is the faster edge
        let volts = own.into_iter().chain(line.volts).reduce(f64::max)?;
        let rate = seconds / (MIDDLE_SHARE * volts);
        let text = |rate: f64| format!("{} per volt", time(rate));
        (rate > max).then(|| (text(rate), text(max)))
    };
    let (takes, allowed) = of_time.or_else(of_rate)?;
    Some(Slow {
        pin,
        takes,
        allowed,
        source,
    })
}

/// Whether the pin is a reset: by its use, or as a pin whose reset capacitor the datasheet speaks of
fn is_reset(cx: &Ctx, pin: PinId) -> bool {
    matches!(cx.pins().what(pin), Some(PinUse::Reset { .. }))
        || pin_data(cx, pin, |d| d.reset_capacitor.is_some()).is_some()
}

/// Whether the pin is a reset or a clock input, where a slow edge counts twice: by its use, else by a clock's name
fn is_edge_sensitive(cx: &Ctx, pin: PinId) -> bool {
    let name = cx.board().pin(pin).name.to_uppercase();
    is_reset(cx, pin)
        || cx.pins().what(pin) == Some(PinUse::ClockIn)
        || ["CLK", "CP", "SCK"].iter().any(|word| name.ends_with(word))
}

impl Check for Io19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The signal nets with a capacitor whose edges only resistors make, against the edge that the datasheets of the
    /// inputs on them allow. A net that nothing moves counts only at a reset input, which waits for its edge.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for net in (0..b.nets.len()).map(NetId::from_index) {
            if cx.power().is_power_net(net) {
                continue;
            }
            let Some(line) = line(cx, net) else {
                continue;
            };
            let found: Vec<Slow> = net_pins(b, net)
                .filter(|pin| cx.fitted(b.pin(*pin).part))
                .filter(|pin| line.moves() || is_reset(cx, *pin))
                .filter_map(|pin| slow(cx, pin, &line))
                .collect();
            if !found.is_empty() {
                out.push(finding(cx, net, &line, &found));
            }
        }
        out
    }
}

fn finding(cx: &Ctx, net: NetId, line: &Line, found: &[Slow]) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = found.iter().map(|s| s.pin).collect();
    let first = &found[0];
    let mut f = cx
        .finding(&META)
        .net(net)
        .pins(pins.iter().copied())
        .related_parts(line.resistors.iter().chain(&line.capacitors).copied())
        .message(format!(
            "{} with {} makes an edge of at least {} on {}, and {} takes {} at most: the input may switch several times or draw current on the way",
            designators(cx, line.resistors.iter().copied()),
            designators(cx, line.capacitors.iter().copied()),
            first.takes,
            b.net(net).name,
            pin_list(cx, &pins),
            first.allowed,
        ))
        .input("siemens", line.siemens)
        .input("farads", line.farads);
    for slow in found {
        f = f.fact(
            format!("{} slowest edge", b.pin_name(slow.pin)),
            &slow.allowed,
            slow.source.clone(),
        );
    }
    if pins.iter().any(|pin| is_edge_sensitive(cx, *pin)) {
        f = f.severity(Severity::Error);
    }
    f.fix("a Schmitt-trigger buffer such as 74LVC1G17 in front of the input, or a smaller capacitor or resistor")
        .build()
}

inventory::submit!(Registered(&Io19));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use erc_model::part_data::{EdgeRate, PinData};

    #[test]
    fn slow_edges() {
        // Slow: the RC of R1 and C1 from a port into U2 (1G08), the pull-up R2 with C2 on the open drain of U3 (1G07)
        // into U4 (1G08), and R3 with C3 on the clock of U5 (595). Right: R4 with C4 into the Schmitt trigger U6, R5
        // with 10 pF into U7, C5 on a net that the output of U6 drives into U8, and R6 with C6 on an enable that
        // nothing moves (U8)
        let opts = crate::testing::with_project("io-19_slow_edges");
        let report = crate::testing::report_with(&super::Io19, "io-19_slow_edges", &opts);
        let found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity()))
            .collect();
        assert!(
            found.contains(&("IO-19:net /RC_A|pin U2.1", Severity::Warning)),
            "{found:?}"
        );
        assert!(
            found.contains(&("IO-19:net /PGOOD|pin U4.1", Severity::Warning)),
            "{found:?}"
        );
        assert!(
            found.contains(&("IO-19:net /SHIFT|pin U5.11", Severity::Error)),
            "{found:?}"
        );
        assert_eq!(found.len(), 3, "{found:?}");
    }

    /// R5 (33 Ω) with 680 pF makes an edge of 14 ns per volt at U7 (1G08 on 3.3 V), which takes 10 ns per volt there and
    /// 20 at 2.5 V
    #[test]
    fn the_limit_is_that_of_the_supply() {
        let sheet = include_str!("../../../test_schematics/sources/io-19_slow_edges.kicad_sch");
        let changed = sheet.replace(r#""Value" "10p""#, r#""Value" "680p""#);
        assert_ne!(changed, sheet);
        let report = crate::testing::report_of(&super::Io19, &changed);
        let found = report
            .findings
            .iter()
            .find(|f| f.fingerprint_names() == "IO-19:net /FAST|pin U7.1")
            .expect("the edge is slower than the limit at 3.3 V");
        assert!(
            found.message.contains("10 ns per volt at most"),
            "{}",
            found.message
        );
    }

    #[test]
    fn limits_by_supply() {
        let row = |from, rate| EdgeRate { from, rate };
        let data = PinData {
            edge_rates: vec![row(1.65, 20e-9), row(3.0, 10e-9), row(4.5, 5e-9)],
            ..PinData::default()
        };
        for (supply, rate) in [
            (Some(2.5), 20e-9),
            (Some(2.85), 20e-9),
            (Some(3.3), 10e-9),
            (Some(5.0), 5e-9),
            (Some(1.2), 20e-9),
            (None, 20e-9),
        ] {
            assert_eq!(super::rate_max(&data, supply), Some(rate), "{supply:?}");
        }
        assert_eq!(super::rate_max(&PinData::default(), Some(3.3)), None);
    }

    #[test]
    fn reset_with_a_limit() {
        // U1 takes 100 ns at its reset: R1 with 100 nF is far slower. U2 has R2 with no capacitor
        let found = crate::testing::fingerprints(&super::Io19, "io-19_reset_limit");
        assert_eq!(found, ["IO-19:net /PORZ1|pin U1.3"], "{found:?}");
    }
}
