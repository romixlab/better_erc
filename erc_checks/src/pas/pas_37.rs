//! `PAS-37` Coupled inductor and topology do not match

use crate::losses::{about, assumed, datasheet};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::named_pins;
use erc_analysis::power_tree::Converter;
use erc_model::part_data::{ConverterTransformer, Figure, PartEntry, PrimarySense};
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct Pas37;

static META: CheckMeta = CheckMeta {
    id: "PAS-37",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rectifier_drop_min",
            default: 0.2,
            unit: "V",
            doc: "the least that the rectifier behind the transformer drops",
            choices: &[],
        },
        Param {
            name: "rectifier_drop_max",
            default: 1.0,
            unit: "V",
            doc: "the most that the rectifier behind the transformer drops",
            choices: &[],
        },
        Param {
            name: "output_error",
            default: 10.0,
            unit: "%",
            doc: "how far the output that the turns ratio gives may be from the voltage of the rail",
            choices: &[],
        },
    ],
};

impl Check for Pas37 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each flyback converter that measures its output at the primary winding, with one transformer at its switching
    /// node and one rectified output: the turns ratio against the one that its resistors are chosen for, the primary
    /// inductance against the shortest times of the switch, and the voltage that the ratio puts on the switch
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter_map(|c| {
                let flyback = Flyback::of(cx, c)?;
                let wrong = [
                    flyback.ratio(cx),
                    flyback.inductance(cx),
                    flyback.voltage(cx),
                ];
                let wrong: Vec<String> = wrong.into_iter().flatten().collect();
                (!wrong.is_empty()).then(|| finding(cx, &flyback, &wrong))
            })
            .collect()
    }
}

/// A flyback converter with its transformer, and the figures of both
struct Flyback<'a> {
    part: PartId,
    transformer: PartId,
    input: NetId,
    rail: NetId,
    /// The voltage of the rail, volts
    volts: f64,
    /// The highest input voltage, volts
    input_max: f64,
    /// The feedback and the reference resistor with their ohms, where the converter has one of each
    resistors: Option<[(PartId, f64); 2]>,
    /// Turns of the primary winding for one of the secondary
    turns: f64,
    /// The inductance of the primary winding, henries
    primary: f64,
    entry: &'a PartEntry,
    sense: &'a PrimarySense,
    magnetics: &'a ConverterTransformer,
}

/// What a figure is about: its typical value, else a limit
fn nominal(figure: &Figure) -> Option<f64> {
    figure.typ.or(figure.min).or(figure.max)
}

impl<'a> Flyback<'a> {
    fn of(cx: &'a Ctx, c: &Converter) -> Option<Flyback<'a>> {
        let entry = cx.part_data().get(c.part)?;
        let sense = entry.data.primary_sense.as_ref()?;
        let (node, input) = (c.switch_node?, c.power_input?);
        let mut at_node: BTreeSet<PartId> = net_pins(cx.board(), node)
            .map(|pin| cx.board().pin(pin).part)
            .filter(|part| cx.fitted(*part))
            .filter(|part| {
                let entry = cx.part_data().get(*part);
                entry.is_some_and(|e| e.data.transformer.is_some())
            })
            .collect();
        let transformer = at_node.pop_first().filter(|_| at_node.is_empty())?;
        let magnetics = cx.part_data().get(transformer)?.data.transformer.as_ref()?;
        let nets = part_nets(cx.board(), transformer);
        if !nets.contains(&input) {
            return None;
        }
        let rail = rectified(cx, &nets, [node, input])?;
        let tree = cx.power_tree();
        Some(Flyback {
            part: c.part,
            transformer,
            input,
            rail,
            volts: tree.volts(rail)?.abs(),
            input_max: tree.volts_max(input)?,
            resistors: resistors(cx, c.part, sense, node),
            turns: nominal(&magnetics.ratio)?,
            primary: nominal(&magnetics.primary)?,
            entry,
            sense,
            magnetics,
        })
    }

    /// The output that the turns ratio gives with the resistors at the converter, volts from least to most
    fn output(&self, cx: &Ctx) -> Option<(f64, f64)> {
        let [(_, feedback), (_, reference)] = self.resistors?;
        let winding = nominal(&self.sense.vref)? * feedback / reference / self.turns;
        Some((
            winding - cx.param(&META, "rectifier_drop_max"),
            winding - cx.param(&META, "rectifier_drop_min"),
        ))
    }

    /// What is wrong when the ratio and the resistors give another output than the rail has
    fn ratio(&self, cx: &Ctx) -> Option<String> {
        let (least, most) = self.output(cx)?;
        let error = cx.param(&META, "output_error") / 100.0;
        if self.volts >= least * (1.0 - error) && self.volts <= most * (1.0 + error) {
            return None;
        }
        let b = cx.board();
        let [(feedback, _), (reference, _)] = self.resistors?;
        Some(format!(
            "with a ratio of {}, {} and {} set {} to about {}, not {}",
            in_turns(self.turns),
            b.part(feedback).designator,
            b.part(reference).designator,
            b.net(self.rail).name,
            about((least + most) / 2.0, Unit::Volt),
            about(self.volts, Unit::Volt),
        ))
    }

    /// The voltage across the primary winding while the secondary conducts, volts
    fn reflected(&self, cx: &Ctx) -> f64 {
        self.turns * (self.volts + cx.param(&META, "rectifier_drop_min"))
    }

    /// The least primary inductance, henries: at its lowest peak current the switch must stay on, and then off, for
    /// its shortest times
    fn primary_min(&self, cx: &Ctx) -> Option<f64> {
        let peak = nominal(&self.sense.peak_min)?;
        let off = nominal(&self.sense.off_time_min)? * self.reflected(cx);
        let on = self
            .entry
            .data
            .figures
            .get("on_time_min")
            .and_then(nominal)
            .map_or(0.0, |seconds| seconds * self.input_max);
        Some(off.max(on) / peak)
    }

    fn inductance(&self, cx: &Ctx) -> Option<String> {
        let least = self.primary_min(cx)?;
        (self.primary < least).then(|| {
            format!(
                "its primary winding has {}, and the shortest on and off times of the switch need at least {}",
                about(self.primary, Unit::Henry),
                about(least, Unit::Henry),
            )
        })
    }

    fn voltage(&self, cx: &Ctx) -> Option<String> {
        let limit = self.sense.switch_max.max?;
        let volts = self.input_max + self.reflected(cx);
        (volts > limit).then(|| {
            format!(
                "at {} on {} the ratio puts {} on the switch, which is rated for {}",
                about(self.input_max, Unit::Volt),
                cx.board().net(self.input).name,
                about(volts, Unit::Volt),
                about(limit, Unit::Volt),
            )
        })
    }
}

/// `6:1`, or `1:2` for a transformer that steps up
fn in_turns(turns: f64) -> String {
    let rounded = |n: f64| (n * 100.0).round() / 100.0;
    if turns >= 1.0 {
        format!("{}:1", rounded(turns))
    } else {
        format!("1:{}", rounded(1.0 / turns))
    }
}

/// The rail behind the one rectifier at the secondary side of a transformer; `None` with several, whose windings may
/// have other ratios
fn rectified(cx: &Ctx, nets: &BTreeSet<NetId>, primary: [NetId; 2]) -> Option<NetId> {
    let secondary = |net: &NetId| !primary.contains(net) && !cx.power().is_ground(*net);
    let mut rails: BTreeSet<NetId> = nets
        .iter()
        .copied()
        .filter(secondary)
        .flat_map(|net| {
            cx.conduction()
                .edges_at(net)
                .filter(move |e| e.element == Element::Diode && e.a == net)
                .map(|e| e.b)
        })
        .filter(secondary)
        .collect();
    rails.pop_first().filter(|_| rails.is_empty())
}

/// The one resistor from the feedback pin to the switching node and the one from the reference pin to ground
fn resistors(
    cx: &Ctx,
    part: PartId,
    sense: &PrimarySense,
    node: NetId,
) -> Option<[(PartId, f64); 2]> {
    let from = |name: &String, to: &dyn Fn(NetId) -> bool| {
        let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
        let net = cx.board().pin(*pins.first()?).net?;
        let mut found = cx
            .conduction()
            .edges_at(net)
            .filter(|e| cx.fitted(e.part) && to(e.far(net)))
            .filter_map(|e| match e.element {
                Element::Resistor(ohms) => Some((e.part, ohms)),
                _ => None,
            });
        let (resistor, ohms) = found.next()?;
        // With two in parallel, or one of unknown value, the output is not known
        let alone = found.next().is_none();
        ohms.filter(|ohms| alone && *ohms > 0.0)
            .map(|ohms| (resistor, ohms))
    };
    Some([
        from(&sense.feedback, &|far| far == node)?,
        from(&sense.reference, &|far| cx.power().is_ground(far))?,
    ])
}

fn finding(cx: &Ctx, flyback: &Flyback, wrong: &[String]) -> Finding {
    let b = cx.board();
    let who = &b.part(flyback.part).designator;
    let transformer = &b.part(flyback.transformer).designator;
    let sense = flyback.sense;
    let mut f = cx
        .finding(&META)
        .parts([flyback.transformer, flyback.part])
        .related_nets([flyback.rail, flyback.input])
        .message(format!(
            "{transformer} does not suit the flyback converter {who}: {}",
            wrong.join("; ")
        ))
        .fact(
            format!("{transformer} turns ratio"),
            in_turns(flyback.turns),
            datasheet(&flyback.magnetics.ratio),
        )
        .input("turns ratio", flyback.turns)
        .fact(
            format!("{transformer} primary inductance"),
            about(flyback.primary, Unit::Henry),
            datasheet(&flyback.magnetics.primary),
        )
        .input("primary inductance", flyback.primary)
        .fact(
            "rectifier drop",
            format!(
                "{} V to {} V",
                cx.param(&META, "rectifier_drop_min"),
                cx.param(&META, "rectifier_drop_max")
            ),
            assumed(cx, &META, "rectifier_drop_max"),
        );
    for net in [flyback.input, flyback.rail] {
        if let Some(fact) = cx.power_tree().voltage(net) {
            let volts = if net == flyback.input {
                flyback.input_max
            } else {
                flyback.volts
            };
            let name = format!("{} voltage", b.net(net).name);
            f = f
                .fact(&name, about(volts, Unit::Volt), fact.source.clone())
                .input(name, volts);
        }
    }
    for (name, figure, unit) in [
        ("reference voltage", &sense.vref, Unit::Volt),
        ("lowest peak current", &sense.peak_min, Unit::Ampere),
        ("switch voltage limit", &sense.switch_max, Unit::Volt),
    ] {
        if let Some(value) = nominal(figure) {
            f = f
                .fact(
                    format!("{who} {name}"),
                    about(value, unit),
                    datasheet(figure),
                )
                .input(name, value);
        }
    }
    let on = flyback.entry.data.figures.get("on_time_min");
    for (name, figure) in [
        ("shortest on-time", on),
        ("shortest off-time", Some(&sense.off_time_min)),
    ] {
        if let Some((figure, seconds)) = figure.and_then(|f| Some((f, nominal(f)?))) {
            let value = format!("{:.0} ns", seconds * 1e9);
            f = f
                .fact(format!("{who} {name}"), value, datasheet(figure))
                .input(name, seconds);
        }
    }
    if let Some(resistors) = flyback.resistors {
        f = f.related_parts(resistors.map(|(part, _)| part));
        for ((_, ohms), name) in resistors.into_iter().zip(["feedback", "reference"]) {
            f = f.input(format!("{name} resistor"), ohms);
        }
    }
    f.fix("a transformer with the ratio and the primary inductance that the converter's datasheet computes for this input and output, or a feedback resistor for the ratio of the one fitted")
        .build()
}

inventory::submit!(Registered(&Pas37));

#[cfg(test)]
mod tests {
    use super::in_turns;

    #[test]
    fn a_ratio_in_words() {
        assert_eq!(in_turns(6.0), "6:1");
        assert_eq!(in_turns(1.0), "1:1");
        assert_eq!(in_turns(0.5), "1:2");
    }

    #[test]
    fn transformers_of_flyback_converters() {
        // T1 (6:1) with the feedback resistor for 2:1, T2 on 72 V to 24 V (217 V at the switch, and 40 µH are
        // too few). Right: T3 (6:1, 48 V to 5 V), T4 (nothing states its ratio)
        let found = crate::testing::fingerprints(&super::Pas37, "pas-37_flyback_transformer");
        assert_eq!(
            found,
            ["PAS-37:part T1|part U1", "PAS-37:part T2|part U2"],
            "{found:?}"
        );
    }
}
