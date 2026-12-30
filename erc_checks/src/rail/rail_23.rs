//! `RAIL-23` Regulator symbol shared by siblings of different voltage

use super::designators;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::fixed_output::fixed_output;
use erc_analysis::power_tree::{Converter, ConverterKind, VoltageBy};
use erc_analysis::value::{format_si, value_text};
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{NetId, PartId, Provenance, Unit};
use erc_parts::db::entries_of;
use erc_parts::mpn::mpns;

pub struct Rail23;

static META: CheckMeta = CheckMeta {
    id: "RAIL-23",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
    ],
    overlaps: &["RAIL-2"],
    params: &[
        Param {
            name: "options_apart_max",
            default: 0.02,
            unit: "",
            doc: "how far the outputs or references of a regulator's part numbers may be apart, as a fraction of the higher",
            choices: &[],
        },
        Param {
            name: "voltage_tolerance",
            default: 0.05,
            unit: "",
            doc: "how far an output may be from the voltage of its rail, as a fraction of it",
            choices: &[],
        },
        Param {
            name: "frequencies_apart_max",
            default: 0.1,
            unit: "",
            doc: "how far the switching frequencies of a regulator's part numbers may be apart, as a fraction of the higher",
            choices: &[],
        },
    ],
};

/// What a part number sets, volts
#[derive(Clone, Copy, PartialEq)]
enum Sets {
    Output(f64),
    /// The feedback reference: the divider makes the output
    Reference(f64),
}

/// A part number on a regulator, or its value, with what it sets
struct Choice {
    field: String,
    number: String,
    sets: Sets,
    source: Provenance,
}

/// A part number on a regulator with the switching frequency in its part data
struct Clocked {
    field: String,
    number: String,
    hertz: f64,
    source: Provenance,
}

/// The rail of a regulator, and the output its divider makes from a reference of 1 V
struct Rail {
    net: NetId,
    /// The voltage the project file or the name gives it
    wanted: Option<(f64, Provenance)>,
    per_reference: Option<f64>,
}

impl Check for Rail23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators with a part number, one output each: what every part number and the value say of the fixed output
    /// or the feedback reference, by the part database or the digits of the number. They must agree, as the divider and
    /// the rail fit only one of them. Where they agree, the switching frequencies of the part numbers must agree too, as
    /// the inductor and the capacitors fit one of them. A number that says nothing is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tree = cx.power_tree();
        tree.converters
            .iter()
            .filter(|c| {
                !matches!(c.kind, ConverterKind::Charger | ConverterKind::LoadSwitch)
                    && tree.of_part(c.part).count() == 1
            })
            .filter_map(|c| {
                let divider = divider(cx, c);
                let choices = choices(cx, c.part, divider.is_some());
                let apart_max = cx.param(&META, "options_apart_max");
                let differ = choices.first().is_some_and(|first| {
                    choices
                        .iter()
                        .any(|o| !agree(first.sets, o.sets, apart_max))
                });
                if differ {
                    Some(finding(cx, c, divider.as_ref(), &choices))
                } else {
                    other_frequency(cx, c.part)
                }
            })
            .collect()
    }
}

fn agree(a: Sets, b: Sets, apart_max: f64) -> bool {
    match (a, b) {
        (Sets::Output(a), Sets::Output(b)) | (Sets::Reference(a), Sets::Reference(b)) => {
            (a - b).abs() <= apart_max * a.abs().max(b.abs())
        }
        _ => false,
    }
}

/// The finding on part numbers that switch at different frequencies. One whose frequency a resistor sets has none.
fn other_frequency(cx: &Ctx, part: PartId) -> Option<Finding> {
    let clocked = frequencies(cx, part);
    let hertz = || clocked.iter().map(|c| c.hertz);
    let (low, high) = (hertz().reduce(f64::min)?, hertz().reduce(f64::max)?);
    if high - low <= cx.param(&META, "frequencies_apart_max") * high {
        return None;
    }
    let who = &cx.board().part(part).designator;
    let shown = |hertz: f64| format_si(hertz, Unit::Hertz);
    let items: Vec<String> = clocked
        .iter()
        .map(|c| format!("{} {} at {}", c.field, c.number, shown(c.hertz)))
        .collect();
    let mut f = cx.finding(&META).part(part).message(format!(
        "the parts named for {who} switch at different frequencies: {}; its inductor and output capacitors fit one of them",
        and_list(&items)
    ));
    for c in &clocked {
        f = f
            .fact(
                format!("{who} {} {}", c.field, c.number),
                shown(c.hertz),
                c.source.clone(),
            )
            .input(format!("{who}.{}", c.field), &c.number)
            .input(format!("{who}.{} frequency", c.field), c.hertz);
    }
    Some(
        f.fix("part numbers of one switching frequency, or an inductor and output capacitors that fit each of them")
            .build(),
    )
}

/// The part numbers of a regulator whose part data gives a switching frequency
fn frequencies(cx: &Ctx, part: PartId) -> Vec<Clocked> {
    let named = mpns(cx.view(), part);
    let numbers: Vec<&str> = named.iter().map(|(_, number)| *number).collect();
    let entries = entries_of(&cx.config().part_files, &numbers);
    named
        .iter()
        .zip(entries)
        .filter_map(|((field, number), entry)| {
            let entry = entry?;
            Some(Clocked {
                field: (*field).to_owned(),
                number: (*number).to_owned(),
                hertz: nominal(entry.data.figures.get("frequency")?)
                    .filter(|hertz| *hertz > 0.0)?,
                source: Provenance::PartDb {
                    file: entry.file,
                    entry: entry.entry,
                },
            })
        })
        .collect()
}

fn divider(cx: &Ctx, c: &Converter) -> Option<Divider> {
    let tap = cx.board().pin(c.feedback?).net?;
    Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), tap)
}

/// The part numbers of a regulator that say what it sets, then its value; none without a part number
fn choices(cx: &Ctx, part: PartId, divided: bool) -> Vec<Choice> {
    let view = cx.view();
    let mut named: Vec<(&str, &str, Provenance)> = mpns(view, part)
        .into_iter()
        .filter_map(|(field, number)| {
            Some((field, number, view.field_fact(part, field)?.source.clone()))
        })
        .collect();
    if named.is_empty() {
        return Vec::new();
    }
    let part_numbers = named.len();
    if let Some(value) = value_text(view, part) {
        named.push((
            value.field,
            value.fact.value.trim(),
            value.fact.source.clone(),
        ));
    }
    let numbers: Vec<&str> = named.iter().map(|n| n.1).collect();
    let entries = entries_of(&cx.config().part_files, &numbers);
    named
        .into_iter()
        .zip(entries)
        .enumerate()
        .filter_map(|(i, ((field, number, written), entry))| {
            // A value beside a divider may name the output that the divider sets
            let in_digits = i < part_numbers || !divided;
            let (sets, source) = says(number, entry.as_ref(), divided, in_digits)?;
            Some(Choice {
                field: field.to_owned(),
                number: number.to_owned(),
                sets,
                source: source.unwrap_or(written),
            })
        })
        .collect()
}

/// What a part number sets, and the database entry that says so. A part whose data has both figures is used by the one
/// its circuit asks for.
fn says(
    number: &str,
    entry: Option<&PartEntry>,
    divided: bool,
    in_digits: bool,
) -> Option<(Sets, Option<Provenance>)> {
    let figure = |key: &str| {
        let entry = entry?;
        let figure = entry.data.figures.get(key)?;
        let source = Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        };
        Some((nominal(figure)?, Some(source)))
    };
    let output = || {
        figure("vout")
            .or_else(|| Some((fixed_output(number).filter(|_| in_digits)?, None)))
            .map(|(volts, source)| (Sets::Output(volts), source))
    };
    let reference = || figure("vfb").map(|(volts, source)| (Sets::Reference(volts), source));
    if divided {
        reference().or_else(output)
    } else {
        output().or_else(reference)
    }
}

/// The typical value of a figure, else the middle of its limits
fn nominal(figure: &Figure) -> Option<f64> {
    figure
        .typ
        .or_else(|| Some((figure.min? + figure.max?) / 2.0))
}

/// The rail a regulator makes with the voltage it is meant to have
fn rail(cx: &Ctx, c: &Converter) -> Option<Rail> {
    let tree = cx.power_tree();
    let by_divider = tree.voltages.iter().find_map(|(net, facts)| {
        let fact = facts
            .iter()
            .find(|f| f.value.1 == VoltageBy::Divider(c.part))?;
        Some((*net, fact.value.0.nominal))
    });
    let net = by_divider.map(|(net, _)| net).or(c.output)?;
    let reference = || {
        let entry = cx.part_data().get(c.part)?;
        nominal(entry.data.figures.get("vfb")?).filter(|v| *v > 0.0)
    };
    let stated = |by: VoltageBy| {
        tree.voltages
            .get(&net)?
            .iter()
            .find(|f| f.value.1 == by && f.value.0.min == f.value.0.max)
            .map(|f| (f.value.0.nominal, f.source.clone()))
    };
    Some(Rail {
        net,
        wanted: stated(VoltageBy::Project).or_else(|| stated(VoltageBy::Name)),
        per_reference: by_divider.and_then(|(_, volts)| Some(volts / reference()?)),
    })
}

impl Rail {
    /// The output with a part that sets this; `None` for a reference without a divider that is understood
    fn output(&self, sets: Sets) -> Option<f64> {
        match sets {
            Sets::Output(volts) => Some(volts),
            Sets::Reference(volts) => Some(volts * self.per_reference?),
        }
    }
}

fn finding(cx: &Ctx, c: &Converter, divider: Option<&Divider>, choices: &[Choice]) -> Finding {
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let rail = rail(cx, c);
    let output = |o: &Choice| rail.as_ref()?.output(o.sets);
    let items: Vec<String> = choices
        .iter()
        .map(|o| {
            let sets = match (o.sets, output(o)) {
                (Sets::Output(v), _) => format!("a fixed {}", volts(v)),
                (Sets::Reference(v), Some(out)) => {
                    format!("a reference of {}, so {}", volts(v), volts(out))
                }
                (Sets::Reference(v), None) => format!("a reference of {}", volts(v)),
            };
            format!("{} {} has {sets}", o.field, o.number)
        })
        .collect();
    let mut f = cx.finding(&META).part(c.part);
    let mut message = format!(
        "the parts named for {who} set different voltages: {}",
        and_list(&items)
    );
    if let Some(d) = divider {
        let parts = d.parts();
        message.push_str(&format!(
            "; its divider is {}",
            designators(cx, parts.iter().copied())
        ));
        f = f.related_parts(parts);
    }
    for o in choices {
        let (Sets::Output(v) | Sets::Reference(v)) = o.sets;
        f = f
            .fact(
                format!("{who} {} {}", o.field, o.number),
                volts(v),
                o.source.clone(),
            )
            .input(format!("{who}.{}", o.field), &o.number)
            .input(format!("{who}.{} volts", o.field), v);
    }
    let mut fix = "part numbers and a value that all name one voltage".to_owned();
    if let Some(rail) = &rail
        && let Some((wanted, source)) = &rail.wanted
    {
        let name = &b.net(rail.net).name;
        message.push_str(&format!("; {name} is meant to have {}", volts(*wanted)));
        f = f
            .related_nets([rail.net])
            .fact(format!("{name} voltage"), volts(*wanted), source.clone())
            .input(format!("{name}.voltage"), wanted);
        let tolerance = cx.param(&META, "voltage_tolerance");
        let off: Vec<&str> = choices
            .iter()
            .filter(|o| {
                output(o).is_some_and(|v| (v.abs() - wanted.abs()).abs() > tolerance * wanted.abs())
            })
            .map(|o| o.field.as_str())
            .collect();
        if !off.is_empty() && off.len() < choices.len() {
            fix = format!("change {}, which does not fit {name}", and_list(&off));
        }
    }
    f.message(message).fix(fix).build()
}

inventory::submit!(Registered(&Rail23));

#[cfg(test)]
mod tests {
    #[test]
    fn siblings_of_another_voltage() {
        // U1's value is the 3.3 V part and its MPN the 1.8 V one, U3's second MPN has another reference, U5's two MPNs
        // are 2.5 V and 2.8 V. Right or not judged: U2 (two makers' 3.3 V parts), U4 (a second MPN without data)
        let found = crate::testing::fingerprints(&super::Rail23, "rail-23_sibling_voltages");
        assert_eq!(
            found,
            ["RAIL-23:part U1", "RAIL-23:part U3", "RAIL-23:part U5"],
            "{found:?}"
        );
    }

    #[test]
    fn siblings_of_another_frequency() {
        // U1 names an LV2862X (770 kHz) and an LV2862Y (2.1 MHz). Right: U2 with two LV2862X
        let found = crate::testing::fingerprints(&super::Rail23, "rail-23_sibling_frequencies");
        assert_eq!(found, ["RAIL-23:part U1"], "{found:?}");
    }
}
