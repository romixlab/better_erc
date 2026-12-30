//! What the parts on a regulator's output rail take, for `RATE-6`, from the supply currents in the part data.
//!
//! The sum is the least that the regulator gives: a part without a figure is left out, so is one with a second supply,
//! because its figure is that of all its supplies together, and so is a switching converter on the rail.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, datasheet, own_rail};
use crate::text::designators;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::ConverterKind;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// The part data's key of the current an IC takes
const SUPPLY_CURRENT: &str = "supply_current";

/// What the loads of a regulator take together
#[derive(Default)]
pub(super) struct Summed<'a> {
    /// The loads with a supply current in their part data
    parts: Vec<(PartId, f64, &'a Figure)>,
    /// The currents the project states for rails made from this one, with the regulator or load switch that passes
    /// each on
    stated: Vec<(PartId, Stated)>,
}

impl<'a> Summed<'a> {
    /// The loads on the output of a regulator. `None` when another supply is on its rail, and when nothing states a
    /// current.
    pub(super) fn of(cx: &'a Ctx, regulator: PartId, output: NetId) -> Option<Summed<'a>> {
        let mut summed = Summed::default();
        let rail = own_rail(cx, regulator, output)?;
        summed.add_rail(cx, &rail, &mut BTreeSet::from([regulator]));
        (!summed.parts.is_empty() || !summed.stated.is_empty()).then_some(summed)
    }

    /// Adds the loads on a rail, and on those that linear regulators and load switches make from it
    fn add_rail(&mut self, cx: &'a Ctx, rail: &BTreeSet<NetId>, seen: &mut BTreeSet<PartId>) {
        let b = cx.board();
        let loads = &cx.power_tree().loads;
        let parts: BTreeSet<PartId> = rail
            .iter()
            .filter_map(|net| loads.get(net))
            .flatten()
            .map(|pin| b.pin(*pin).part)
            .collect();
        for part in parts {
            if !seen.insert(part) {
                continue;
            }
            if let Some((amperes, figure)) = supply_current(cx, part)
                && is_fed_by(cx, part, rail)
            {
                self.parts.push((part, amperes, figure));
            }
            for converter in cx.power_tree().of_part(part) {
                let passes = matches!(
                    converter.kind,
                    ConverterKind::Linear | ConverterKind::LoadSwitch
                );
                let from_here = converter.power_input.is_some_and(|net| rail.contains(&net));
                let Some(output) = converter
                    .output
                    .filter(|net| passes && from_here && !rail.contains(net))
                else {
                    continue;
                };
                let Some(behind) = own_rail(cx, part, output) else {
                    continue;
                };
                match Stated::largest(cx, &behind) {
                    Some(stated) => self.stated.push((part, stated)),
                    None => self.add_rail(cx, &behind, seen),
                }
            }
        }
    }

    pub(super) fn amperes(&self) -> f64 {
        let parts = self.parts.iter().map(|(_, amperes, _)| amperes);
        let stated = self.stated.iter().map(|(_, stated)| &stated.amperes);
        parts.chain(stated).sum()
    }

    /// `U2, U3 and U4, whose supply currents add up to 435 mA`, `the 450 mA of +1V8 behind U2`
    pub(super) fn describe(&self, cx: &Ctx) -> String {
        let who = designators(cx, self.parts.iter().map(|(part, ..)| *part));
        let currents = if self.parts.len() > 1 {
            "supply currents"
        } else {
            "supply current"
        };
        let sum = about(self.amperes(), Unit::Ampere);
        if self.stated.is_empty() {
            return if self.parts.len() > 1 {
                format!("{who}, whose {currents} add up to {sum}")
            } else {
                format!("{who}, whose {currents} is {sum}")
            };
        }
        let behind: Vec<String> = self
            .stated
            .iter()
            .map(|(part, stated)| {
                let switch = &cx.board().part(*part).designator;
                format!("the {} behind {switch}", stated.describe(cx))
            })
            .collect();
        if self.parts.is_empty() {
            let together = if behind.len() > 1 {
                format!(", {sum} together")
            } else {
                String::new()
            };
            return behind.join(" and ") + &together;
        }
        format!(
            "{who}, whose {currents} and {} add up to {sum}",
            behind.join(" and ")
        )
    }

    /// Adds each current to a finding's facts and inputs
    pub(super) fn state<'c, 'f>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'f>,
    ) -> FindingBuilder<'c, 'f> {
        let f = f
            .related_parts(self.parts.iter().map(|(part, ..)| *part))
            .related_parts(self.stated.iter().map(|(part, _)| *part))
            .fact(
                "loads at the same time",
                about(self.amperes(), Unit::Ampere),
                Provenance::Assumed {
                    rule: "all parts on the rail run at the same time".to_owned(),
                },
            );
        let f = self.parts.iter().fold(f, |f, (part, amperes, figure)| {
            let name = format!("{} supply current", cx.board().part(*part).designator);
            f.fact(
                name.as_str(),
                about(*amperes, Unit::Ampere),
                datasheet(figure),
            )
            .input(name, *amperes)
        });
        self.stated
            .iter()
            .fold(f, |f, (_, stated)| stated.state(cx, f))
    }
}

/// The current that a part takes while it runs: the typical one, else the highest
fn supply_current<'a>(cx: &'a Ctx, part: PartId) -> Option<(f64, &'a Figure)> {
    let figure = cx.part_data().get(part)?.data.figures.get(SUPPLY_CURRENT)?;
    let amperes = figure.typ.or(figure.max).filter(|a| *a > 0.0)?;
    Some((amperes, figure))
}

/// Whether all supply pins of a part are on the rail. A net with nothing but capacitors beside the part is the output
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
