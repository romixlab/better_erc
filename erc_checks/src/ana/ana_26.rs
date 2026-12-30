//! `ANA-26` Signal beyond the supply of an analog switch or mux

use super::ana_amp_levels::ROUNDING;
use super::supply_span::{net_range, span_text, tolerant};
use crate::conn::circuit_protect::inner_at;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::{InnerEdge, Kind, When};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Pin;
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Board, EcadPinType, Fact, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana26;

static META: CheckMeta = CheckMeta {
    id: "ANA-26",
    category: "ANA",
    severity: Severity::Error,
    tier: Tier::Mid,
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
    params: &[Param {
        name: "margin",
        default: 0.3,
        unit: "V",
        doc: "How far a signal may go beyond the switch's supply pins: the usual absolute maximum of a CMOS analog \
              switch is its supply plus or minus 0.3 V",
        choices: &[],
    }],
};

/// Whether a pin name is a switch channel: `COM`, `NO1`, `NC` (normally closed: a no-connect pin is told apart by its
/// type), `S1`, `S2A`, `D`, `DA`, `Y3`, `Z`, `X`, `D+`, `1D-`
fn channel_name(name: &str) -> bool {
    let n: String = name
        .trim_start_matches("~{")
        .trim_end_matches('}')
        .to_uppercase();
    let tail_ok = |t: &str| {
        t.chars().all(|c| c.is_ascii_digit())
            || (t.len() == 1 && t.chars().all(|c| c.is_ascii_alphabetic()))
    };
    if (n.contains('+') || n.contains('-'))
        && n.replace(|c: char| c.is_ascii_digit() || c == '+' || c == '-', "") == "D"
    {
        return true;
    }
    if let Some(t) = n.strip_prefix("COM") {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix("NO").or_else(|| n.strip_prefix("NC")) {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix('S') {
        let digits = t.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let letters = t.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        return (!digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && t.len() - digits.len() <= 1)
            || (t.len() - letters.len() == 1
                && !letters.is_empty()
                && letters.chars().all(|c| c.is_ascii_digit()));
    }
    if let Some(t) = n.strip_prefix('D') {
        return tail_ok(t);
    }
    if let Some(t) = n.strip_prefix(['X', 'Y']) {
        return tail_ok(t);
    }
    n == "Z"
}

/// Whether a pin is a supply pin: power input by type, or a supply name
fn supply_pin(b: &Board, pin: PinId) -> bool {
    let p = b.pin(pin);
    if p.etype.get() == Some(&EcadPinType::PowerIn) {
        return true;
    }
    let n = p.name.to_uppercase();
    matches!(
        n.as_str(),
        "VCC" | "VDD" | "V+" | "VSS" | "V-" | "VEE" | "GND" | "VL" | "VPOS" | "VNEG"
    )
}

/// What a switch's description says when its channels take more than its supply: fault-protected or overvoltage
/// tolerant parts, and USB data switches, whose I/O pins are commonly 5.5 V tolerant (TS3USB221A); without the
/// part's absolute maximum such a part is judged below its supply only
const TOLERANT: &[&str] = &[
    "usb",
    "tolerant",
    "fault-protected",
    "fault protected",
    "fault protection",
    "overvoltage",
    "over-voltage",
];

/// What a channel net sees: its own voltage, or that behind the fitted resistors on it
struct Seen {
    lo: f64,
    hi: f64,
    /// The nets the voltage comes from
    from: Vec<NetId>,
    /// The resistors between, when the voltage is one resistor away
    via: Vec<PartId>,
    /// The voltages it rests on
    sources: Vec<Volts>,
}

/// The voltage of a net, lowest and highest, with its source
struct Volts {
    net: NetId,
    lo: f64,
    hi: f64,
    source: Provenance,
}

/// A resistor on a channel net
struct Arm {
    part: PartId,
    /// `None` when the value does not read
    ohms: Option<f64>,
    far: NetId,
    /// `None` for a ground
    volts: Option<Volts>,
}

/// The voltages a channel net sees: its own; else what the resistors from it to nets of known voltage and to
/// grounds divide them to. Each net one resistor away instead (following further waits for NET-10) when a value does
/// not read, or when a resistor goes to a connector whose voltage is not known: what is plugged in there can move the
/// divider.
fn seen(cx: &Ctx, net: NetId) -> Vec<Seen> {
    if let Some((lo, hi, source)) = net_range(cx, net) {
        return vec![Seen {
            lo,
            hi,
            from: vec![net],
            via: Vec::new(),
            sources: vec![Volts {
                net,
                lo,
                hi,
                source,
            }],
        }];
    }
    let b = cx.board();
    let mut arms = Vec::new();
    let mut leaves_the_board = false;
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        let pins = &b.part(part).pins;
        if !cx.fitted(part) || !cx.classes().get(part).is_resistor() || pins.len() != 2 {
            continue;
        }
        let Some(far) = pins.iter().find(|q| **q != pin).and_then(|q| b.pin(*q).net) else {
            continue;
        };
        let volts = net_range(cx, far).map(|(lo, hi, source)| Volts {
            net: far,
            lo,
            hi,
            source,
        });
        if volts.is_some() || cx.power().is_ground(far) {
            arms.push(Arm {
                part,
                ohms: cx.values().get(part).value,
                far,
                volts,
            });
        } else {
            leaves_the_board |= net_pins(b, far).any(|q| {
                let part = b.pin(q).part;
                cx.fitted(part) && cx.classes().get(part).is_connector()
            });
        }
    }
    if let Some((lo, hi)) = divided(&arms).filter(|_| !leaves_the_board) {
        return vec![Seen {
            lo,
            hi,
            from: arms.iter().map(|arm| arm.far).collect(),
            via: arms.iter().map(|arm| arm.part).collect(),
            sources: arms.into_iter().filter_map(|arm| arm.volts).collect(),
        }];
    }
    arms.into_iter()
        .filter_map(|arm| {
            let volts = arm.volts?;
            Some(Seen {
                lo: volts.lo,
                hi: volts.hi,
                from: vec![arm.far],
                via: vec![arm.part],
                sources: vec![volts],
            })
        })
        .collect()
}

/// The voltage, lowest and highest, where the resistors meet with no other load; `None` when a value does not read
/// or is 0 Ω, or no net at their far ends has a voltage
fn divided(arms: &[Arm]) -> Option<(f64, f64)> {
    if arms.iter().all(|arm| arm.volts.is_none()) {
        return None;
    }
    let (mut siemens, mut lo, mut hi) = (0.0, 0.0, 0.0);
    for arm in arms {
        let ohms = arm.ohms.filter(|ohms| *ohms > 0.0)?;
        siemens += 1.0 / ohms;
        if let Some(volts) = &arm.volts {
            lo += volts.lo / ohms;
            hi += volts.hi / ohms;
        }
    }
    Some((lo / siemens, hi / siemens))
}

/// The supply span of a switch: (lowest, highest) supply voltage, with the supply nets; `None` without a rail of a
/// known voltage above ground
fn supply(cx: &Ctx, part: PartId) -> Option<(f64, f64, Vec<NetId>)> {
    let b = cx.board();
    let power = cx.power();
    let mut nets: Vec<NetId> = b
        .part(part)
        .pins
        .iter()
        .filter(|p| supply_pin(b, **p))
        .filter_map(|p| b.pin(*p).net)
        .filter(|n| power.volts(*n).is_some())
        .collect();
    nets.sort();
    nets.dedup();
    let volts: Vec<f64> = nets.iter().filter_map(|n| power.volts(*n)).collect();
    let hi = volts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lo = volts.iter().copied().fold(f64::INFINITY, f64::min).min(0.0);
    (hi > 0.0).then_some((lo, hi, nets))
}

/// What the datasheet says of the voltage at channel pins, the lowest of several pins
struct Limits {
    /// The absolute maximum, volts
    abs_max: Fact<f64>,
    /// The highest voltage that the part is specified for, volts
    operating: Option<Fact<f64>>,
}

/// The limits of the channel pins of a net by the part data; `None` when a pin has no absolute maximum there, or one
/// that depends on a supply whose voltage is not known
fn limits(cx: &Ctx, pins: &[PinId]) -> Option<Limits> {
    let lowest = |of: fn(&Pin) -> Option<&Fact<Level>>| -> Option<Fact<f64>> {
        let each: Option<Vec<Fact<f64>>> = pins
            .iter()
            .map(|pin| {
                let pin = cx.pins().get(*pin)?;
                let supply = pin.supply.as_ref().and_then(|s| cx.power().volts(s.value));
                let limit = of(pin)?;
                let volts = limit.value.volts(supply)?;
                Some(limit.clone().map(|_| volts))
            })
            .collect();
        each?.into_iter().min_by(|a, b| a.value.total_cmp(&b.value))
    };
    Some(Limits {
        abs_max: lowest(|pin| pin.abs_max.as_ref())?,
        operating: lowest(|pin| pin.operating_max.as_ref()),
    })
}

/// The pins at the ends of the contacts in a switch's circuit: its channels, whatever their names
fn circuit_channels(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    let conduction = cx.conduction();
    if !conduction.inner.parts.contains(&part) {
        return BTreeSet::new();
    }
    let b = cx.board();
    let contacts = conduction.inner.edges.iter();
    contacts
        .filter(|(_, inner)| inner.kind == Kind::Contact)
        .map(|(i, _)| &conduction.edges[*i])
        .filter(|edge| edge.part == part)
        .flat_map(|edge| [edge.pins.0, edge.pins.1])
        .filter(|pin| !supply_pin(b, *pin))
        .collect()
}

/// A diode in a switch's circuit between a channel and a supply pin
struct Steer<'c> {
    supply: NetId,
    volts: f64,
    inner: &'c InnerEdge,
}

/// The diodes by which a channel net of a switch drives a supply, and by which a supply holds it up, by the circuit: the
/// supply that conducts first of each. `None` where the circuit has none, which does not say that there is none.
fn steers<'c>(cx: &'c Ctx, part: PartId, net: NetId) -> (Option<Steer<'c>>, Option<Steer<'c>>) {
    let b = cx.board();
    let power = cx.power();
    let mut up: Option<Steer> = None;
    let mut down: Option<Steer> = None;
    for (edge, inner) in inner_at(cx, net) {
        if edge.part != part || inner.when != When::Always {
            continue;
        }
        // A clamp conducts from its anode as a diode does
        let is_up = edge.a == net && inner.kind == Kind::Diode;
        let is_down = edge.b == net && matches!(inner.kind, Kind::Diode | Kind::Clamp);
        let supply = edge.far(net);
        if !(is_up || is_down) || !supply_pin(b, edge.pin_at(supply)) {
            continue;
        }
        let volts = if power.is_ground(supply) {
            0.0
        } else if let Some(volts) = power.volts(supply) {
            volts
        } else {
            continue;
        };
        let steer = Steer {
            supply,
            volts,
            inner,
        };
        if is_up && up.as_ref().is_none_or(|first| volts < first.volts) {
            up = Some(steer);
        } else if is_down && down.as_ref().is_none_or(|first| volts > first.volts) {
            down = Some(steer);
        }
    }
    (up, down)
}

impl Check for Ana26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted analog switch or multiplexer with a supply of known voltage: a channel pin (COM, NO, NC, S, D,
    /// Y, Z, D+) that sees a voltage ([`seen`]) beyond the lowest or highest supply by more than `margin`;
    /// a tolerant part (see [`TOLERANT`]) only below its lowest supply. Where the circuit of the part is known, the
    /// ends of its contacts are the channels too, and a diode in it from a channel to a supply says which supply counts,
    /// also for a part that calls itself tolerant. The absolute maximum of the part data, where it has one, takes the
    /// place of the supply and the margin above; between the highest voltage that the part is specified for and that
    /// maximum the finding is a warning.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let margin = cx.param(&META, "margin");
        let mut out = Vec::new();
        for part in cx
            .view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p) == PartClass::AnalogSwitch)
        {
            let Some((lo, hi, supplies)) = supply(cx, part) else {
                continue;
            };
            let channels = circuit_channels(cx, part);
            let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
            for pin in &b.part(part).pins {
                let p = b.pin(*pin);
                let kind = p.etype.get().copied();
                let control = matches!(
                    kind,
                    Some(
                        EcadPinType::Input
                            | EcadPinType::Output
                            | EcadPinType::PowerIn
                            | EcadPinType::PowerOut
                            | EcadPinType::NoConnect
                    )
                );
                let is_channel = channels.contains(pin) || !control && channel_name(&p.name);
                if let Some(net) = p.net.filter(|_| is_channel && !p.no_connect) {
                    by_net.entry(net).or_default().push(*pin);
                }
            }
            let tolerant = tolerant(b, part, TOLERANT);
            let u = &b.part(part).designator;
            for (net, pins) in by_net {
                let (up, down) = steers(cx, part, net);
                let highest = up.as_ref().map_or(hi, |steer| steer.volts);
                let lowest = down.as_ref().map_or(lo, |steer| steer.volts);
                // The supplies of the whole part, but where a diode leads to one of them the channel has that one
                let mut nets = supplies.clone();
                if let Some(steer) = up.as_ref().filter(|steer| steer.volts < hi) {
                    nets = vec![steer.supply];
                }
                let limits = limits(cx, &pins);
                let supply_text =
                    format!("{} ({})", span_text(lowest, highest), net_names(cx, &nets));
                for s in seen(cx, net) {
                    let over = match &limits {
                        Some(l) => s.hi > l.abs_max.value + ROUNDING,
                        None => (!tolerant || up.is_some()) && s.hi > highest + margin,
                    };
                    let under = s.lo < lowest - margin;
                    // Survives, but the datasheet says nothing about how it switches there
                    let unspecified = limits
                        .as_ref()
                        .and_then(|l| l.operating.as_ref())
                        .filter(|operating| !over && s.hi > operating.value + margin);
                    if !over && !under && unspecified.is_none() {
                        continue;
                    }
                    let way = if s.via.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " through {} from {}",
                            designators(cx, s.via.iter().copied()),
                            net_names(cx, &s.from)
                        )
                    };
                    let stated = limits.as_ref().filter(|_| over).map(|l| &l.abs_max);
                    let beyond = match (stated, unspecified) {
                        (Some(limit), _) => format!(
                            "above the absolute maximum of {} for a channel of {u}",
                            format_si(limit.value, Unit::Volt)
                        ),
                        (None, Some(limit)) if !under => format!(
                            "above the {} that {u} is specified for",
                            format_si(limit.value, Unit::Volt)
                        ),
                        _ => format!("beyond {u}'s supply {supply_text}"),
                    };
                    let harm = match (over, under) {
                        (false, false) => {
                            "it may not pass the signal whole, nor block it while the channel is off"
                        }
                        (true, false) if up.is_none() && stated.is_some() => {
                            "it damages the switch, or flows into its supply or its other channels"
                        }
                        (true, true) => {
                            "its ESD diodes to both supplies conduct, back-power the rails and let the signal leak into \
                             the other channels"
                        }
                        (true, false) => {
                            "its ESD diode to the positive supply conducts, back-powers that rail and lets the signal \
                             leak into the other channels"
                        }
                        _ => {
                            "its ESD diode to the negative supply conducts and the switch leaks into the other channels \
                             or latches up"
                        }
                    };
                    let mut f = cx
                        .finding(&META)
                        .part(part)
                        .pins(pins.iter().copied())
                        .net(net)
                        .related_nets(supplies.iter().copied())
                        .message(format!(
                            "{} sees {}{way}, {beyond}: {harm}",
                            pin_list(cx, &pins),
                            span_text(s.lo, s.hi),
                        ));
                    if !over && !under {
                        f = f.severity(Severity::Warning);
                    }
                    for (name, limit) in [
                        ("absolute maximum", stated),
                        ("highest specified voltage", unspecified),
                    ] {
                        if let Some(limit) = limit {
                            f = f
                                .fact(
                                    format!("{name} of {}", pin_list(cx, &pins)),
                                    format_si(limit.value, Unit::Volt),
                                    limit.source.clone(),
                                )
                                .input(name, limit.value);
                        }
                    }
                    let ways = [(&up, over), (&down, under)].into_iter();
                    for steer in ways.filter_map(|(steer, is_on)| steer.as_ref().filter(|_| is_on))
                    {
                        f = f.fact(
                            format!("way to {}", b.net(steer.supply).name),
                            steer.inner.words(&|pin| b.pin_name(pin)),
                            steer.inner.source(),
                        );
                    }
                    for volts in s.sources {
                        f = f.fact(
                            format!("voltage of {}", b.net(volts.net).name),
                            span_text(volts.lo, volts.hi),
                            volts.source,
                        );
                    }
                    f = f
                        .fact(
                            "margin",
                            format_si(margin, Unit::Volt),
                            cx.param_source(&META, "margin"),
                        )
                        .fix(
                            "keep the signal within the switch's supply: a fault-protected switch, supplies that span \
                             the signal, or a clamp or divider before the switch",
                        );
                    if !s.via.is_empty() {
                        f = f.related_parts(s.via).related_nets(s.from);
                    }
                    out.push(f.build());
                }
            }
        }
        out
    }
}

/// `+3V3, GND`: nets by name
fn net_names(cx: &Ctx, nets: &[NetId]) -> String {
    let names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    names.join(", ")
}

inventory::submit!(Registered(&Ana26));

#[cfg(test)]
mod tests {
    use super::channel_name;

    #[test]
    fn channel_names() {
        for n in [
            "COM", "COM1", "NO", "NO2", "NC", "NC1", "S1", "S2A", "SA1", "D", "DA", "D1", "Y3",
            "Z", "X", "D+", "1D-", "D2+",
        ] {
            assert!(channel_name(n), "{n}");
        }
        for n in ["S", "SEL", "EN", "IN1", "VDD", "A0", "OE", "~{OE}"] {
            assert!(!channel_name(n), "{n}");
        }
    }

    #[test]
    fn switch_supply() {
        // U1 NO through R1 from +12V and NC on -12V, U2 COM on FAULT (-20 to 20 V) and NC through R3 from INJ (7 V),
        // U4 (USB switch) 1D- on -12V; U1 COM on MEAS, U2 NO, U3 (+-15 V supply), U4 D+ through R5 from +5V (5.5 V
        // tolerant) and U5 (supply of unknown voltage) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Ana26, "ana-26_switch_supply"),
            [
                "ANA-26:net -12V|part U1|pin U1.6",
                "ANA-26:net -12V|part U4|pin U4.8",
                "ANA-26:net /FAULT|part U2|pin U2.4",
                "ANA-26:net /NC_2|part U2|pin U2.6",
                "ANA-26:net /NO_1|part U1|pin U1.5"
            ]
        );
    }

    /// The switch OWNSW between I0 on `signal` and COM, with a diode from I0 to each of these pins; VCC has 5 V and VIO
    /// 1.8 V
    fn own_switch(signal: &str, diodes: &[&str]) -> Vec<String> {
        const P: &str = "passive";
        let mut own = r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWNSW"
match = ["OWNSW*"]
[[part.pin]]
names = ["I0", "COM", "EN", "VCC", "VIO", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
between = ["I0", "COM"]
on = { high = ["EN"] }
off = "blocks"
doc = "D p. 2"
"#
        .to_owned();
        for to in diodes {
            own += &format!(
                "[[part.circuit.diode]]\nfrom = \"I0\"\nto = \"{to}\"\ndoc = \"D p. 3\"\n"
            );
        }
        let design = crate::testing::netlist(&[
            (
                "U1",
                "Analog_Switch:OWNSW",
                "OWNSW",
                &[
                    ("I0", P, signal),
                    ("COM", P, "/COM"),
                    ("EN", "input", "/EN"),
                    ("VCC", "power_in", "+5V"),
                    ("VIO", "power_in", "+1V8"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U2",
                "Interface:OTHER",
                "OTHER",
                &[
                    ("VDD", "power_in", signal),
                    ("OUT", "output", "/EN"),
                    ("IN", "input", "/COM"),
                    ("GND", "power_in", "GND"),
                ],
            ),
        ]);
        let mut opts = crate::RunOptions::default();
        opts.config.part_files = [("own.toml".to_owned(), own)].into();
        let report = crate::run_with(&[&super::Ana26], &design, &opts).unwrap();
        let found = report.findings.iter();
        found
            .map(|f| format!("{}: {}", f.fingerprint_names(), f.message))
            .collect()
    }

    #[test]
    fn the_circuit_names_the_channels_and_their_diodes() {
        // I0 is a channel by the contact at it: 3.3 V is within the supplies, 12 V is above them
        assert_eq!(own_switch("+3V3", &[]), Vec::<String>::new());
        let found = own_switch("+12V", &["VCC"]);
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(
            found.starts_with("ANA-26:net +12V|part U1|pin U1.1: "),
            "{found}"
        );
        // The diode to VIO conducts at 3.3 V
        let found = own_switch("+3V3", &["VCC", "VIO"]);
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(
            found.starts_with("ANA-26:net +3V3|part U1|pin U1.1: "),
            "{found}"
        );
        assert!(found.contains("(+1V8)"), "{found}");
    }

    /// The findings on a USB switch that takes 7 V and is specified up to 5.5 V, on 3.3 V, with a channel on `signal`
    fn usb_switch(signal: &str) -> Vec<(crate::Severity, String)> {
        const P: &str = "passive";
        let design = crate::testing::netlist(&[(
            "U1",
            "Analog_Switch:TS3USB221A",
            "TS3USB221A",
            &[
                ("1D+", P, signal),
                ("D+", P, "/COM"),
                ("S", "input", "GND"),
                ("VCC", "power_in", "+3V3"),
                ("GND", "power_in", "GND"),
            ],
        )]);
        let opts = crate::RunOptions::default();
        let report = crate::run_with(&[&super::Ana26], &design, &opts).unwrap();
        let found = report.findings.into_iter();
        found.map(|f| (f.severity, f.message)).collect()
    }

    #[test]
    fn the_datasheet_says_what_a_channel_takes() {
        let found = usb_switch("+5V");
        assert!(found.is_empty(), "{found:?}");
        let found = usb_switch("+6V");
        let [(crate::Severity::Warning, says)] = &found[..] else {
            panic!("one warning: {found:?}");
        };
        assert!(
            says.contains("above the 5.5 V that U1 is specified for"),
            "{says}"
        );
        let found = usb_switch("+12V");
        let [(crate::Severity::Error, says)] = &found[..] else {
            panic!("one error: {found:?}");
        };
        assert!(says.contains("above the absolute maximum of 7 V"), "{says}");
    }

    #[test]
    fn absolute_maximum() {
        // U1 takes 7 V and is specified up to 5.5 V: 2D+ on +12V. Right: 1D+ on +5V, both with a supply of 3.3 V. U2
        // takes 0.5 V above its 3.3 V: NO on +5V.
        assert_eq!(
            crate::testing::fingerprints(&super::Ana26, "ana-26_absolute_maximum"),
            [
                "ANA-26:net +12V|part U1|pin U1.3",
                "ANA-26:net +5V|part U2|pin U2.1",
            ]
        );
    }

    #[test]
    fn divided_signals() {
        // U1 NO behind R3 and R4 (12 V to 6 V), U2 NO behind R5 and R6 (12 V to 1.1 V) with R7 to a connector.
        // Right: U1 NC behind R1 and R2 (12 V to 1.1 V)
        assert_eq!(
            crate::testing::fingerprints(&super::Ana26, "ana-26_divided_signals"),
            [
                "ANA-26:net /HALF|part U1|pin U1.1",
                "ANA-26:net /TENTH_OPEN|part U2|pin U2.1",
            ]
        );
    }
}
