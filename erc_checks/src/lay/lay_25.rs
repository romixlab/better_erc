//! `LAY-25` Hot part next to a sensitive one

use super::{NM_PER_MM, distance};
use crate::losses::{
    Stated, about, assumed, datasheet, least_on_ohms, net_current, output_current, series_current,
    switched_current,
};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::layout::{BoardData, Layout, Pt};
use erc_model::passive::Technology;
use erc_model::{PartClass, PartId, Provenance, Unit};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

pub struct Lay25;

static META: CheckMeta = CheckMeta {
    id: "LAY-25",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Layout,
        Need::Board(BoardData::Positions),
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise",
            default: 5.0,
            unit: "°C",
            doc: "how much a hot part may warm the board at an oscillator, a crystal, a reference or an ADC",
            choices: &[],
        },
        Param {
            name: "sensor_rise",
            default: 1.0,
            unit: "°C",
            doc: "how much a hot part may warm the board at a temperature sensor",
            choices: &[],
        },
        Param {
            name: "capacitor_rise",
            default: 10.0,
            unit: "°C",
            doc: "how much a hot part may warm the board at an aluminium electrolytic capacitor, whose life halves with each 10 °C",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 70.0,
            unit: "µm",
            doc: "the thickness of all copper that spreads the heat, together: two full layers of 35 µm",
            choices: &[],
        },
    ],
};

/// The figures of TI's application note AN-2020, table 1: 1 cm² of 35 µm copper has 71.4 °C/W from edge to edge, and
/// 1 cm² of a board's surface gives 1 mW/°C to still air
const SHEET_C_PER_W: f64 = 71.4;
const SHEET_COPPER_UM: f64 = 35.0;
const AIR_W_PER_CM2_C: f64 = 0.001;
const MM_PER_CM: f64 = 10.0;

/// The step and the end of the sum for K0, whose terms fall faster than e^-x·cosh(t)
const K0_STEP: f64 = 0.05;
const K0_EXPONENT_MAX: f64 = 40.0;

/// Nearer than this to the middle of the hot part the board is as warm as at this distance, mm
const NEAREST_MM: f64 = 1.0;

/// The modified Bessel function K0 for x > 0: the sum of its integral of e^(-x·cosh t) over t from 0 on, which is exact
/// to many digits as the terms fall off so fast
fn bessel_k0(x: f64) -> f64 {
    let mut sum = 0.5 * (-x).exp();
    let mut t = K0_STEP;
    loop {
        let exponent = x * t.cosh();
        if exponent.is_nan() || exponent > K0_EXPONENT_MAX {
            return sum * K0_STEP;
        }
        sum += (-exponent).exp();
        t += K0_STEP;
    }
}

/// How much warmer than far away a board is at a distance from a part that heats it, °C for each watt. The heat spreads
/// in the copper and leaves both faces to still air.
fn rise_per_watt(mm: f64, copper_um: f64) -> f64 {
    let sheet = SHEET_C_PER_W * SHEET_COPPER_UM / copper_um;
    let decay = (2.0 * AIR_W_PER_CM2_C * sheet).sqrt();
    sheet / TAU * bessel_k0(mm.max(NEAREST_MM) / MM_PER_CM * decay)
}

/// A part that turns power into heat
struct Hot {
    part: PartId,
    watts: f64,
    /// Whether it makes at least this much, and not at most
    least: bool,
    /// The stated currents it follows from, each once
    loads: Vec<Stated>,
    /// What it rests on besides the current: names, values and sources
    from: Vec<(String, String, Provenance)>,
    /// What would make less heat
    less: &'static str,
}

impl Hot {
    /// Takes in the heat that another output of the same part makes
    fn add(&mut self, other: Hot) {
        if other.watts > self.watts {
            self.less = other.less;
        }
        self.watts += other.watts;
        self.least |= other.least;
        for load in other.loads {
            if !self.loads.iter().any(|l| l.net == load.net) {
                self.loads.push(load);
            }
        }
        for fact in other.from {
            if !self.from.iter().any(|(name, _, _)| *name == fact.0) {
                self.from.push(fact);
            }
        }
    }
}

/// The heat of a diode in series with a supply: its forward voltage in the part data times the stated current
fn hot_diode(cx: &Ctx, part: PartId) -> Option<Hot> {
    let figure = cx
        .part_data()
        .get(part)?
        .data
        .figures
        .get("forward_voltage")?;
    let volts = figure.typ.or(figure.max).filter(|v| *v > 0.0)?;
    let load = series_current(cx, part)?.stated;
    let who = &cx.board().part(part).designator;
    Some(Hot {
        part,
        watts: volts * load.amperes,
        least: false,
        loads: vec![load],
        from: vec![(
            format!("{who} forward voltage"),
            format_si(volts, Unit::Volt),
            datasheet(figure),
        )],
        less: "a diode with a lower forward voltage",
    })
}

/// The heat of a resistor in series with a supply
fn hot_resistor(cx: &Ctx, part: PartId) -> Option<Hot> {
    let ohms = cx.values().get(part).value.filter(|v| *v > 0.0)?;
    let load = series_current(cx, part)?.stated;
    Some(Hot {
        part,
        watts: load.amperes * load.amperes * ohms,
        least: false,
        loads: vec![load],
        from: Vec::new(),
        less: "a smaller resistance",
    })
}

/// The stated current of a load that a part with one transistor switches to ground, when no other does too
fn sunk_current(cx: &Ctx, part: PartId) -> Option<Stated> {
    let power = cx.power();
    let is_transistor = |e: &&Edge| matches!(e.element, Element::Transistor { .. });
    let mut own = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == part)
        .filter(is_transistor);
    let (Some(channel), None) = (own.next(), own.next()) else {
        return None;
    };
    let drain = channel.a;
    // One from a rail to ground discharges it: the current of the rail is not its own
    let is_load = power.is_ground(channel.b)
        && !power.is_rail(drain)
        && !power.switching_nodes.contains(&drain);
    let at_drain = cx.conduction().edges_at(drain).filter(is_transistor);
    (is_load && at_drain.count() == 1).then(|| net_current(cx, drain))?
}

/// The heat of a MOSFET that is on all the time, in the lowest on-resistance its datasheet guarantees
fn hot_mosfet(cx: &Ctx, part: PartId) -> Option<Hot> {
    let (ohms, figure) = least_on_ohms(cx, part)?;
    let load = switched_current(cx, part)
        .map(|c| c.stated)
        .or_else(|| sunk_current(cx, part))?;
    let who = &cx.board().part(part).designator;
    Some(Hot {
        part,
        watts: load.amperes * load.amperes * ohms,
        least: false,
        loads: vec![load],
        from: vec![(
            format!("{who} on-resistance"),
            format_si(ohms, Unit::Ohm),
            datasheet(figure),
        )],
        less: "a MOSFET with a lower on-resistance",
    })
}

/// The heat of a regulator. One that is linear burns the difference of its voltages. A buck or boost makes at least
/// what the current burns in the switches it has inside: the one at the higher voltage is on for the ratio of the lower
/// voltage to the higher one, the one to ground for the rest. Its losses at the switching edges come on top. Converters
/// of one part that make one output together share its current evenly.
fn hot_regulator(cx: &Ctx, c: &Converter) -> Option<Hot> {
    let (tree, b) = (cx.power_tree(), cx.board());
    let (input, output) = (c.power_input?, c.output?);
    let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
    let (volts_in, volts_out) = (from.value.0.nominal, made.value.0.nominal);
    let load = output_current(cx, c.part, output)?;
    let phases = tree.of_part(c.part).filter(|o| o.output == Some(output));
    let current = load.amperes / phases.count() as f64;
    let mut facts: Vec<(String, String, Provenance)> = [(input, from), (output, made)]
        .map(|(net, fact)| {
            (
                format!("{} voltage", b.net(net).name),
                format_si(fact.value.0.nominal, Unit::Volt),
                fact.source.clone(),
            )
        })
        .to_vec();
    let falls = volts_in > volts_out && volts_out > 0.0;
    let rises = volts_out > volts_in && volts_in > 0.0;
    let (high_share, amperes) = match c.kind {
        ConverterKind::Linear if volts_in > volts_out => {
            return Some(Hot {
                part: c.part,
                watts: (volts_in - volts_out) * current,
                least: false,
                loads: vec![load],
                from: facts,
                less: "a switching regulator, a lower input voltage",
            });
        }
        ConverterKind::Buck if falls => (volts_out / volts_in, current),
        ConverterKind::Boost if rises => (volts_in / volts_out, current * volts_out / volts_in),
        _ => return None,
    };
    let figures = &cx.part_data().get(c.part)?.data.figures;
    let who = &b.part(c.part).designator;
    let mut ohms = 0.0;
    for (key, name, share) in [
        ("switch_ohms_high", "high-side switch", high_share),
        ("switch_ohms_low", "switch to ground", 1.0 - high_share),
    ] {
        let Some(figure) = figures.get(key) else {
            continue;
        };
        let Some(each) = figure.typ.or(figure.min) else {
            continue;
        };
        ohms += share * each;
        let source = datasheet(figure);
        facts.push((format!("{who} {name}"), format_si(each, Unit::Ohm), source));
    }
    (ohms > 0.0).then(|| Hot {
        part: c.part,
        watts: amperes * amperes * ohms,
        least: true,
        loads: vec![load],
        from: facts,
        less: "a converter with less resistance in its switches",
    })
}

/// The regulators, and the resistors, diodes and MOSFETs in the way of a current the project states
fn hot_parts(cx: &Ctx) -> Vec<Hot> {
    let mut out: Vec<Hot> = Vec::new();
    for c in &cx.power_tree().converters {
        let Some(hot) = hot_regulator(cx, c) else {
            continue;
        };
        match out.iter_mut().find(|h| h.part == hot.part) {
            Some(same) => same.add(hot),
            None => out.push(hot),
        }
    }
    for part in cx.components().filter(|p| cx.fitted(*p)) {
        let class = cx.classes().get(part);
        out.extend(if class.is_diode() {
            hot_diode(cx, part)
        } else if class.is_resistor() {
            hot_resistor(cx, part)
        } else {
            hot_mosfet(cx, part)
        });
    }
    out
}

/// What makes a part mind the heat
#[derive(Clone, Copy, PartialEq, Eq)]
enum Minds {
    Crystal,
    Oscillator,
    Reference,
    Adc,
    TemperatureSensor,
    /// An aluminium one with a liquid in it, which dries out
    Electrolytic,
}

impl Minds {
    fn name(self) -> &'static str {
        match self {
            Minds::Crystal => "crystal",
            Minds::Oscillator => "oscillator",
            Minds::Reference => "voltage reference",
            Minds::Adc => "ADC",
            Minds::TemperatureSensor => "temperature sensor",
            Minds::Electrolytic => "electrolytic capacitor",
        }
    }

    /// By class, and an IC by what its description calls it before it goes into what it has inside
    fn of(cx: &Ctx, part: PartId) -> Option<Minds> {
        match cx.classes().get(part) {
            PartClass::Crystal => return Some(Minds::Crystal),
            PartClass::Oscillator => return Some(Minds::Oscillator),
            PartClass::Ic => {}
            class if class.is_capacitor() => {
                let technology = cx.passive_tech().get(part)?.technology()?;
                let is_wet = matches!(technology, Technology::AlWet | Technology::AlHybrid);
                return is_wet.then_some(Minds::Electrolytic);
            }
            _ => return None,
        }
        let p = cx.board().part(part);
        let symbol = p.symbol.map(|s| &cx.board().symbols[s.index()]);
        let texts = [
            p.field("Description").unwrap_or(""),
            symbol.map_or("", |s| s.description.as_str()),
        ];
        texts.into_iter().find_map(described)
    }
}

/// Whether an IC is a voltage reference, by its description
pub(crate) fn is_voltage_reference(cx: &Ctx, part: PartId) -> bool {
    matches!(Minds::of(cx, part), Some(Minds::Reference))
}

/// What a description calls an IC, by its words before `with`, `integrated` and the like
fn described(text: &str) -> Option<Minds> {
    let text = text.to_lowercase().replace(['-', '/'], " ");
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take_while(|w| {
            !matches!(
                *w,
                "with" | "integrated" | "internal" | "including" | "for" | "built"
            )
        })
        .collect();
    let has = |phrase: &[&str]| words.windows(phrase.len()).any(|w| w == phrase);
    if has(&["temperature", "sensor"]) || has(&["thermometer"]) {
        Some(Minds::TemperatureSensor)
    } else if has(&["voltage", "reference"]) {
        Some(Minds::Reference)
    } else if has(&["adc"]) || has(&["analog", "to", "digital", "converter"]) {
        Some(Minds::Adc)
    } else {
        None
    }
}

/// The middle of a part's pads, or its anchor where the file states no pads
fn middle(layout: &Layout, part: PartId) -> Option<Pt> {
    let footprint = layout.footprints.iter().find(|f| f.part == Some(part))?;
    if !layout.states.has(BoardData::Pads) {
        return Some(footprint.at);
    }
    let pads = footprint.pads.iter().map(|id| layout.pad(*id).at);
    Some(draw_check::Rect::around(pads)?.center())
}

/// A part that a hot one warms
struct Warmed {
    part: PartId,
    minds: Minds,
    /// nm
    away: f64,
    /// °C
    rise: f64,
}

fn finding(cx: &Ctx, layout: &Layout, hot: &Hot, warmed: &[Warmed], copper_um: f64) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let who = &b.part(hot.part).designator;
    let said: Vec<String> = warmed
        .iter()
        .map(|w| {
            format!(
                "the {} {}, {} away, by about {:.1} °C",
                w.minds.name(),
                b.part(w.part).designator,
                u.len((w.away / 1e5).round() as i64 * 100_000),
                w.rise
            )
        })
        .collect();
    let loads: Vec<String> = hot.loads.iter().map(|l| l.describe(cx)).collect();
    let mut f = cx
        .finding(&META)
        .part(hot.part)
        .related_parts(warmed.iter().map(|w| w.part))
        .message(format!(
            "{who} turns {} {} into heat at the {} and warms the board at {}",
            if hot.least { "at least" } else { "up to" },
            about(hot.watts, Unit::Watt),
            and_list(&loads),
            and_list(&said)
        ))
        .fact(
            "positions",
            "middle to middle",
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "copper that spreads the heat",
            format!("{copper_um} µm"),
            assumed(cx, &META, "copper"),
        )
        .input("heat", format!("{:.2e}", hot.watts));
    for (name, value, source) in &hot.from {
        f = f.fact(name.as_str(), value.as_str(), source.clone());
    }
    let limits: BTreeMap<&str, f64> = warmed
        .iter()
        .map(|w| {
            let name = limit(w.minds);
            (name, cx.param(&META, name))
        })
        .collect();
    for (name, degrees) in limits {
        f = f.fact(
            name,
            format!("at most {degrees} °C"),
            cx.param_source(&META, name),
        );
    }
    for load in &hot.loads {
        f = load.state(cx, f);
    }
    f.fix(format!(
        "more distance, a slot or a gap in the pours between them, or less heat: {}",
        hot.less
    ))
    .build()
}

/// The parameter with the highest rise a part may see
fn limit(minds: Minds) -> &'static str {
    match minds {
        Minds::TemperatureSensor => "sensor_rise",
        Minds::Electrolytic => "capacitor_rise",
        _ => "rise",
    }
}

impl Check for Lay25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators, series resistors, series diodes and MOSFETs whose heat follows from a stated current, each with
    /// the crystals, oscillators, references, ADCs, temperature sensors and aluminium electrolytics where they warm the
    /// board more than `rise`, `sensor_rise` or `capacitor_rise`: the heat spreads evenly in `copper` and leaves both faces of a large board to still air
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let copper_um = cx.param(&META, "copper").max(1.0);
        let minding: Vec<(PartId, Minds, Pt)> = cx
            .components()
            .filter(|p| cx.fitted(*p))
            .filter_map(|p| Some((p, Minds::of(cx, p)?, middle(layout, p)?)))
            .collect();
        let mut out = Vec::new();
        for hot in hot_parts(cx) {
            let Some(from) = middle(layout, hot.part) else {
                continue;
            };
            let mut warmed: Vec<Warmed> = minding
                .iter()
                .filter(|(part, _, _)| *part != hot.part)
                .map(|(part, minds, at)| {
                    let away = distance(from, *at);
                    Warmed {
                        part: *part,
                        minds: *minds,
                        away,
                        rise: hot.watts * rise_per_watt(away / NM_PER_MM, copper_um),
                    }
                })
                .filter(|w| w.rise > cx.param(&META, limit(w.minds)))
                .collect();
            warmed.sort_by(|a, b| a.away.total_cmp(&b.away));
            if !warmed.is_empty() {
                out.push(finding(cx, layout, &hot, &warmed, copper_um));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay25));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn heat_in_a_board() {
        // Known values of K0
        assert!((bessel_k0(0.1) - 2.4271).abs() < 1e-4);
        assert!((bessel_k0(1.0) - 0.4210).abs() < 1e-4);
        assert!((rise_per_watt(5.0, 70.0) - 12.2).abs() < 0.1);
        assert!(rise_per_watt(5.0, 35.0) > rise_per_watt(5.0, 70.0));
    }

    #[test]
    fn what_descriptions_say() {
        for (text, minds) in [
            (
                "Digital temperature sensor, I2C",
                Some("temperature sensor"),
            ),
            (
                "Precision Voltage Reference, 2.5V",
                Some("voltage reference"),
            ),
            ("16-bit analog-to-digital converter", Some("ADC")),
            ("DAC with internal voltage reference", None),
            ("Fan controller for a temperature sensor", None),
        ] {
            assert_eq!(described(text).map(Minds::name), minds, "{text}");
        }
    }

    // U1 burns 0.85 W: 6 mm from the temperature sensor U2 and 6 mm from the crystal Y1. Right: Y2, 60 mm away, and U4, a
    // second sensor beside U3, a regulator with no stated current
    #[test]
    fn parts_beside_a_hot_regulator() {
        const SCHEMATIC: &str = "lay-25_hot_neighbours";
        let found = fingerprints_with(&Lay25, SCHEMATIC, &with_project(SCHEMATIC));
        assert_eq!(found, ["LAY-25:part U1"], "{found:?}");
    }
    // D1 burns 0.66 W, 6 mm from the temperature sensor U2. Right: the crystal Y1, 20 mm away
    #[test]
    fn a_sensor_beside_a_hot_diode() {
        const SCHEMATIC: &str = "lay-25_hot_diode";
        let report = crate::testing::report_with(&Lay25, SCHEMATIC, &with_project(SCHEMATIC));
        let [found] = report.findings.as_slice() else {
            panic!("{:?}", report.findings);
        };
        assert!(found.message.starts_with("D1 "), "{}", found.message);
        assert!(found.message.contains("temperature sensor U2"));
        assert!(!found.message.contains("Y1"), "{}", found.message);
    }

    // U1 burns at least 1.06 W in its switches, 6 mm from the electrolytic C2. Q1 burns 0.8 W, 6 mm from the crystal Y1,
    // and Q3, which switches a load to ground, 0.66 W beside Y3. Right: the ceramic C1, 5 mm from U1, the electrolytic
    // C3, 26 mm away, and Y2 beside Q2 with 1 A
    #[test]
    fn hot_switches() {
        const SCHEMATIC: &str = "lay-25_hot_switches";
        let report = crate::testing::report_with(&Lay25, SCHEMATIC, &with_project(SCHEMATIC));
        let said = |who: &str| {
            let of = |m: &&String| m.starts_with(&format!("{who} "));
            let messages: Vec<&String> = report.findings.iter().map(|f| &f.message).collect();
            messages.into_iter().find(of).cloned().unwrap_or_default()
        };
        assert_eq!(report.findings.len(), 3, "{:?}", report.findings);
        let u1 = said("U1");
        assert!(
            u1.contains("at least") && u1.contains("electrolytic capacitor C2"),
            "{u1}"
        );
        assert!(!u1.contains("C1") && !u1.contains("C3"), "{u1}");
        assert!(said("Q1").contains("crystal Y1"), "{}", said("Q1"));
        assert!(said("Q3").contains("crystal Y3"), "{}", said("Q3"));
    }

    // U1 has two outputs that turn 51 mW each into heat: each alone warms the temperature sensor U2, 6 mm away, by less
    // than 1 °C, both together by more. Right: the sensor U3, 24 mm away
    #[test]
    fn two_outputs_warm_together() {
        const SCHEMATIC: &str = "lay-25_two_outputs";
        let report = crate::testing::report_with(&Lay25, SCHEMATIC, &with_project(SCHEMATIC));
        let [found] = report.findings.as_slice() else {
            panic!("{:?}", report.findings);
        };
        assert!(found.message.starts_with("U1 "), "{}", found.message);
        assert!(found.message.contains("/+3V3 and "), "{}", found.message);
        assert!(found.message.contains("temperature sensor U2"));
        assert!(!found.message.contains("U3"), "{}", found.message);
    }
}
