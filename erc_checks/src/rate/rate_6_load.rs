//! What a regulator has to give, for `RATE-6`: the current stated for its output, else what the parts on its rail take,
//! from the supply currents in the part data.
//!
//! The sum is the least that the regulator gives: a part without a figure is left out, so is one with a supply that
//! does not come from the regulator, because its figure is that of all its supplies together. A switching converter on
//! the rail counts with the power of its own output, without its losses.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, datasheet, own_rail};
use crate::pas::paspower_circuit::switches;
use crate::text::designators;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// The part data's key of the current an IC takes
const SUPPLY_CURRENT: &str = "supply_current";

/// What a regulator has to give
pub(super) enum Load<'a> {
    Stated(Stated),
    Summed(Summed<'a>),
}

impl<'a> Load<'a> {
    /// The load on the output of a regulator. `None` when another supply is on its rail, and when nothing states a
    /// current.
    pub(super) fn of(cx: &'a Ctx, regulator: PartId, output: NetId) -> Option<Load<'a>> {
        Load::beside(cx, regulator, output, &mut BTreeSet::new())
    }

    /// [`Load::of`], without the parts in `seen`, which are counted already
    fn beside(
        cx: &'a Ctx,
        regulator: PartId,
        output: NetId,
        seen: &mut BTreeSet<PartId>,
    ) -> Option<Load<'a>> {
        seen.insert(regulator);
        let rail = own_rail(cx, regulator, output)?;
        if let Some(stated) = Stated::largest(cx, &rail) {
            return Some(Load::Stated(stated));
        }
        let summed = Summed::of(cx, rail, seen);
        (!summed.is_empty()).then_some(Load::Summed(summed))
    }

    pub(super) fn amperes(&self) -> f64 {
        match self {
            Load::Stated(stated) => stated.amperes,
            Load::Summed(summed) => summed.amperes(),
        }
    }

    /// `the 450 mA of +3V3`, or what the parts of a sum take
    pub(super) fn describe(&self, cx: &Ctx) -> String {
        match self {
            Load::Stated(stated) => format!("the {}", stated.describe(cx)),
            Load::Summed(summed) => summed.describe(cx),
        }
    }

    /// Adds each current to a finding's facts and inputs
    pub(super) fn state<'c, 'f>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'f>,
    ) -> FindingBuilder<'c, 'f> {
        match self {
            Load::Stated(stated) => stated.state(cx, f),
            Load::Summed(summed) => {
                let f = f.fact(
                    "loads at the same time",
                    about(summed.amperes(), Unit::Ampere),
                    Provenance::Assumed {
                        rule: "all parts on the rail run at the same time".to_owned(),
                    },
                );
                summed.state(cx, f)
            }
        }
    }
}

/// A switching converter on a rail: what it takes there for its own output
struct Switched<'a> {
    part: PartId,
    output: NetId,
    amperes: f64,
    /// How the current follows from the output
    rule: String,
    load: Load<'a>,
}

impl<'a> Switched<'a> {
    /// `None` when the load of its output or one of the two voltages is not known
    fn of(
        cx: &'a Ctx,
        converter: &Converter,
        input: NetId,
        seen: &mut BTreeSet<PartId>,
    ) -> Option<Switched<'a>> {
        let output = converter.output?;
        let tree = cx.power_tree();
        let volts_in = tree.volts_max(input).filter(|v| *v > 0.0)?;
        let volts_out = tree.volts(output)?.abs();
        let load = Load::beside(cx, converter.part, output, seen)?;
        Some(Switched {
            part: converter.part,
            output,
            amperes: load.amperes() * volts_out / volts_in,
            rule: format!(
                "{} at {} out of {}, without losses",
                about(load.amperes(), Unit::Ampere),
                format_si(volts_out, Unit::Volt),
                format_si(volts_in, Unit::Volt)
            ),
            load,
        })
    }
}

/// What the loads of a regulator take together
#[derive(Default)]
pub(super) struct Summed<'a> {
    /// The loads with a supply current in their part data
    parts: Vec<(PartId, f64, &'a Figure)>,
    /// The currents the project states for rails made from this one, with the regulator or load switch that passes
    /// each on
    stated: Vec<(PartId, Stated)>,
    /// The switching converters on the rail
    switched: Vec<Switched<'a>>,
}

impl<'a> Summed<'a> {
    /// Adds up the loads on a rail, and on those that linear regulators and load switches make from it
    fn of(cx: &'a Ctx, rail: BTreeSet<NetId>, seen: &mut BTreeSet<PartId>) -> Summed<'a> {
        let mut summed = Summed::default();
        // The nets whose whole current comes from the regulator and is added up here
        let mut nets = rail.clone();
        let mut todo = vec![rail];
        let mut loads = BTreeSet::new();
        while let Some(rail) = todo.pop() {
            for part in loads_on(cx, &rail) {
                if seen.contains(&part) || !loads.insert(part) {
                    continue;
                }
                for converter in cx.power_tree().of_part(part) {
                    let input = converter.power_input.filter(|net| rail.contains(net));
                    let output = converter.output.filter(|net| !nets.contains(net));
                    let (Some(input), Some(output)) = (input, output) else {
                        continue;
                    };
                    if switches(converter) {
                        summed
                            .switched
                            .extend(Switched::of(cx, converter, input, seen));
                        continue;
                    }
                    let passes = matches!(
                        converter.kind,
                        ConverterKind::Linear | ConverterKind::LoadSwitch
                    );
                    let Some(behind) = own_rail(cx, part, output).filter(|_| passes) else {
                        continue;
                    };
                    match Stated::largest(cx, &behind) {
                        Some(stated) => summed.stated.push((part, stated)),
                        None => {
                            nets.extend(&behind);
                            todo.push(behind);
                        }
                    }
                }
            }
        }
        for part in loads {
            if seen.insert(part)
                && let Some((amperes, figure)) = supply_current(cx, part)
                && is_fed_by(cx, part, &nets)
            {
                summed.parts.push((part, amperes, figure));
            }
        }
        summed
    }

    fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.stated.is_empty() && self.switched.is_empty()
    }

    fn amperes(&self) -> f64 {
        let parts = self.parts.iter().map(|(_, amperes, _)| amperes);
        let stated = self.stated.iter().map(|(_, stated)| &stated.amperes);
        let switched = self.switched.iter().map(|s| &s.amperes);
        parts.chain(stated).chain(switched).sum()
    }

    /// `U2, U3 and U4, whose supply currents add up to 435 mA`, `the 450 mA of +1V8 behind U2`, `the 91 mA that U5
    /// takes for +1V2`
    fn describe(&self, cx: &Ctx) -> String {
        let b = cx.board();
        let who = designators(cx, self.parts.iter().map(|(part, ..)| *part));
        let currents = if self.parts.len() > 1 {
            "supply currents"
        } else {
            "supply current"
        };
        let sum = about(self.amperes(), Unit::Ampere);
        let mut others: Vec<String> = self
            .stated
            .iter()
            .map(|(part, stated)| {
                let switch = &b.part(*part).designator;
                format!("the {} behind {switch}", stated.describe(cx))
            })
            .collect();
        others.extend(self.switched.iter().map(|s| {
            format!(
                "the {} that {} takes for {}",
                about(s.amperes, Unit::Ampere),
                b.part(s.part).designator,
                b.net(s.output).name
            )
        }));
        if others.is_empty() {
            return if self.parts.len() > 1 {
                format!("{who}, whose {currents} add up to {sum}")
            } else {
                format!("{who}, whose {currents} is {sum}")
            };
        }
        if self.parts.is_empty() {
            let together = if others.len() > 1 {
                format!(", {sum} together")
            } else {
                String::new()
            };
            return others.join(" and ") + &together;
        }
        format!(
            "{who}, whose {currents} and {} add up to {sum}",
            others.join(" and ")
        )
    }

    /// Adds each current to a finding's facts and inputs
    fn state<'c, 'f>(&self, cx: &Ctx, f: FindingBuilder<'c, 'f>) -> FindingBuilder<'c, 'f> {
        let b = cx.board();
        let f = f
            .related_parts(self.parts.iter().map(|(part, ..)| *part))
            .related_parts(self.stated.iter().map(|(part, _)| *part))
            .related_parts(self.switched.iter().map(|s| s.part));
        let f = self.parts.iter().fold(f, |f, (part, amperes, figure)| {
            let name = format!("{} supply current", b.part(*part).designator);
            f.fact(
                name.as_str(),
                about(*amperes, Unit::Ampere),
                datasheet(figure),
            )
            .input(name, *amperes)
        });
        let f = self
            .stated
            .iter()
            .fold(f, |f, (_, stated)| stated.state(cx, f));
        self.switched.iter().fold(f, |f, s| {
            let f = f.fact(
                format!("{} input current", b.part(s.part).designator),
                about(s.amperes, Unit::Ampere),
                Provenance::Derived {
                    rule: s.rule.clone(),
                },
            );
            match &s.load {
                Load::Stated(stated) => stated.state(cx, f),
                Load::Summed(summed) => summed.state(cx, f),
            }
        })
    }
}

/// The parts that take a supply from a rail
fn loads_on(cx: &Ctx, rail: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let loads = &cx.power_tree().loads;
    rail.iter()
        .filter_map(|net| loads.get(net))
        .flatten()
        .map(|pin| cx.board().pin(*pin).part)
        .collect()
}

/// The current that a part takes while it runs: the typical one, else the highest
fn supply_current<'a>(cx: &'a Ctx, part: PartId) -> Option<(f64, &'a Figure)> {
    let figure = cx.part_data().get(part)?.data.figures.get(SUPPLY_CURRENT)?;
    let amperes = figure.typ.or(figure.max).filter(|a| *a > 0.0)?;
    Some((amperes, figure))
}

/// Whether all supply pins of a part are on the nets. Another net with nothing but capacitors beside the part is the output
/// of its internal regulator.
fn is_fed_by(cx: &Ctx, part: PartId, rail: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    let is_supply = |used: PinUse| used == PinUse::Supply;
    cx.pins()
        .of_part(cx.view(), part, is_supply)
        .filter_map(|pin| b.pin(pin).net)
        .all(|net| {
            rail.contains(&net)
                || net_pins(b, net).all(|pin| {
                    let other = b.pin(pin).part;
                    other == part || cx.classes().get(other).is_capacitor()
                })
        })
}
