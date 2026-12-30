//! What each part of a chain adds to a reading, for `ANA-24` and `ANA-25`: the chains (NET-25) of the board's ADC
//! inputs with the class figures (CFG-8) of their stages.
//!
//! Both checks compare a part that its maker sells as a precision part with the rest of its chains. They speak only
//! where every use of that part is a chain that was read: a reference that feeds a connector too may be a precision
//! part for what is behind it.

use super::ana_amp_levels::datasheet;
use super::analog_path::{adc_input, sense_amps};
use super::connected;
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use erc_analysis::analog::amp_units;
use erc_analysis::calc::drift;
use erc_analysis::chain::{Chain, Circuit, SenseAmp, Sink, StageKind, Way, chains};
use erc_analysis::class_figures::{Contribution, Place, Quantity, Used, contributions};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// How far a limit is from a typical value, where a datasheet gives no limit: most parts stay within three standard
/// deviations, and a typical value is about one
const LIMIT_OF_TYPICAL: f64 = 3.0;

/// What a part adds to one quantity of a chain, over the temperature range of the board for a drift
pub(super) struct Added {
    /// The share of full scale
    pub share: f64,
    pub used: Vec<Used>,
}

/// A chain with what its parts add
pub(super) struct Graded {
    pub chain: Chain,
    pub converter: PartId,
    /// Whether the converter has a gain of its own, which the netlist does not tell
    pub has_gain: bool,
    /// The step of the converter as a share of full scale
    step: Option<f64>,
    contributions: Vec<Contribution>,
    kelvin: f64,
}

/// The chains of a board
pub(super) struct Grades {
    pub chains: Vec<Graded>,
    /// How far the board goes from 25 °C, K
    pub kelvin: f64,
    pub kelvin_source: Provenance,
}

impl Grades {
    /// The chains of every connected ADC input. `swing` names the check's parameter for a board without stated
    /// temperatures.
    pub fn of(cx: &Ctx, meta: &CheckMeta, swing: &str) -> Grades {
        let (kelvin, kelvin_source) = temperature_swing(cx, meta, swing);
        let data = &cx.part_data().entries;
        let amps: Vec<SenseAmp> = sense_amps(cx)
            .into_iter()
            .filter_map(|amp| {
                Some(SenseAmp {
                    part: amp.part,
                    pos: amp.pos,
                    neg: amp.neg,
                    out: amp.out?,
                })
            })
            .collect();
        let circuit = Circuit {
            view: cx.view(),
            classes: cx.classes(),
            values: cx.values(),
            power: cx.power(),
            pins: cx.pins(),
            tree: cx.power_tree(),
            conduction: cx.conduction(),
            data,
            sense_amps: &amps,
        };
        let chains = chains(circuit, &sinks(cx))
            .into_iter()
            .map(|chain| {
                let converter = cx.board().pin(chain.sink.pin).part;
                let figure = |key: &str| {
                    let figure = data.get(&converter)?.data.figures.get(key)?;
                    figure.max.or(figure.typ)
                };
                let mut found = contributions(&chain, cx.view(), data, cx.passive_tech());
                if chain.ratiometric {
                    // The reading may not depend on the reference
                    found.retain(|c| !matches!(c.place, Place::Stage(Way::Reference, _)));
                }
                Graded {
                    converter,
                    has_gain: figure("adc_gain_max").is_some_and(|gain| gain > 1.0),
                    step: figure("adc_bits").map(|bits| (-bits).exp2()),
                    contributions: found,
                    chain,
                    kelvin,
                }
            })
            .collect();
        Grades {
            chains,
            kelvin,
            kelvin_source,
        }
    }

    /// The parts before the converters that their data marks as a precision grade
    pub fn precise(&self, cx: &Ctx) -> BTreeSet<PartId> {
        self.chains
            .iter()
            .flat_map(|g| Quantity::ALL.into_iter().flat_map(move |q| g.stages(q)))
            .filter(|part| is_precise(cx, *part))
            .collect()
    }

    /// Every chain that a part before a converter belongs to; `None` when the part also serves something that is no chain
    pub fn all_uses(&self, cx: &Ctx, part: PartId) -> Option<Vec<&Graded>> {
        let uses: Vec<&Graded> = self
            .chains
            .iter()
            .filter(|g| g.chain.has(cx.view(), part))
            .collect();
        let outputs: BTreeSet<NetId> = uses
            .iter()
            .flat_map(|g| [&g.chain.signal, &g.chain.reference])
            .flat_map(|path| &path.stages)
            .filter(|stage| stage.part == Some(part))
            .map(|stage| stage.output)
            .collect();
        let b = cx.board();
        let other_unit = cx.classes().is(part, PartClass::Opamp)
            && amp_units(b, part).iter().any(|unit| {
                connected(cx, unit.out).is_some_and(|net| {
                    let follows_itself = unit.inn.and_then(|p| b.pin(p).net) == Some(net)
                        && net_pins(b, net).all(|p| b.pin(p).part == part);
                    !follows_itself && !outputs.contains(&net)
                })
            });
        // What the part gives goes on through a buffer or a bead: whoever takes it behind one uses the part too
        let onward: BTreeSet<NetId> = uses
            .iter()
            .flat_map(|g| [&g.chain.signal, &g.chain.reference])
            .filter_map(|path| {
                let at = path.stages.iter().position(|s| s.part == Some(part))?;
                Some(path.stages.iter().take(at + 1).map(|s| s.output))
            })
            .flatten()
            .collect();
        // A diode from the way to a rail or to ground protects a pin and takes nothing
        let is_clamp = |diode: PartId| {
            b.part(diode).pins.iter().all(|pin| {
                b.pin(*pin)
                    .net
                    .is_none_or(|net| cx.power().is_power_net(net) || onward.contains(&net))
            })
        };
        let served = onward.iter().flat_map(|net| net_pins(b, *net)).all(|pin| {
            let other = b.pin(pin).part;
            let class = cx.classes().get(other);
            other == part
                || (class.is_diode() && !class.is_led() && is_clamp(other))
                || !cx.fitted(other)
                || class.is_capacitor()
                || class == PartClass::TestPoint
                || uses.iter().any(|g| g.chain.has(cx.view(), other))
        });
        (served && !other_unit).then_some(uses)
    }
}

impl Graded {
    /// The factor from a contribution to what it is over the board's temperatures
    fn range(&self, quantity: Quantity) -> f64 {
        match quantity {
            Quantity::Drift => self.kelvin,
            Quantity::Error | Quantity::Noise => 1.0,
        }
    }

    fn sum<'g>(
        &self,
        quantity: Quantity,
        found: impl IntoIterator<Item = &'g Contribution>,
    ) -> Option<Added> {
        let found: Vec<&Contribution> = found.into_iter().collect();
        let share = quantity.combine(found.iter().map(|c| c.share));
        (!found.is_empty()).then(|| Added {
            share: share * self.range(quantity),
            used: found.iter().flat_map(|c| c.used.clone()).collect(),
        })
    }

    fn of_part(
        &self,
        part: PartId,
        quantity: Quantity,
    ) -> impl Iterator<Item = &Contribution> + Clone {
        self.contributions
            .iter()
            .filter(move |c| c.part == Some(part) && c.quantity == quantity)
    }

    /// The least that a part adds, by the figures that are known
    pub fn at_least(&self, part: PartId, quantity: Quantity) -> Option<Added> {
        self.sum(quantity, self.of_part(part, quantity))
    }

    /// The most that a part adds: a typical value counts three times, and `None` when a figure is missing
    pub fn at_most(&self, part: PartId, quantity: Quantity) -> Option<Added> {
        let found = self.of_part(part, quantity);
        if !found.clone().all(|c| c.complete) {
            return None;
        }
        let typical = found.clone().any(|c| c.typical);
        let mut added = self.sum(quantity, found)?;
        // The peak-to-peak noise that a datasheet calls typical is what the part has
        if typical && quantity != Quantity::Noise {
            added.share *= LIMIT_OF_TYPICAL;
        }
        Some(added)
    }

    /// The ICs before the converter that add to a quantity
    pub fn stages(&self, quantity: Quantity) -> BTreeSet<PartId> {
        self.contributions
            .iter()
            .filter(|c| c.quantity == quantity && c.place != Place::Converter)
            .filter_map(|c| c.part)
            .collect()
    }

    /// The least that everything but `part` adds, the step of the converter included
    pub fn others(&self, part: PartId, quantity: Quantity) -> Option<Added> {
        let others = self
            .contributions
            .iter()
            .filter(|c| c.quantity == quantity && c.part != Some(part));
        let mut added = self.sum(quantity, others).unwrap_or(Added {
            share: 0.0,
            used: Vec::new(),
        });
        added.share = quantity.combine([added.share, self.step?]);
        Some(added)
    }

    /// The smallest amount of a quantity that makes a difference in the reading: the step of the converter, for a
    /// noise the converter's own where that is known and larger
    pub fn resolved(&self, quantity: Quantity) -> Option<f64> {
        let step = self.step?;
        Some(match quantity {
            Quantity::Error | Quantity::Drift => step,
            Quantity::Noise => self
                .at_most(self.converter, quantity)
                .map_or(step, |own| step.max(own.share)),
        })
    }

    /// Whether a figure of the part in volts is multiplied by a gain that is not known
    pub fn behind_unknown_gain(&self, part: PartId) -> bool {
        self.has_gain
            && self.chain.signal.stages.iter().any(|s| {
                s.part == Some(part)
                    && matches!(s.kind, StageKind::Amplifier | StageKind::SenseAmplifier)
            })
    }
}

/// Whether the part data marks a part as a precision grade
pub(super) fn is_precise(cx: &Ctx, part: PartId) -> bool {
    cx.part_data()
        .get(part)
        .is_some_and(|entry| entry.data.precision.is_some())
}

/// Every connected ADC input of the board
fn sinks(cx: &Ctx) -> Vec<Sink> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .flat_map(|part| b.part(part).pins.iter().copied())
        .filter(|pin| connected(cx, Some(*pin)).is_some_and(|net| !cx.power().is_ground(net)))
        .filter_map(|pin| adc_input(cx, pin))
        .map(|input| Sink {
            pin: input.pin,
            reference: input.reference,
            reference_net: input.reference_net,
        })
        .collect()
}

/// How far the board goes from 25 °C, by the project's ambient temperatures, else by the parameter
fn temperature_swing(cx: &Ctx, meta: &CheckMeta, param: &str) -> (f64, Provenance) {
    if let Some(range) = cx.config().intent.ambient {
        let source = Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: "intent.ambient".to_owned(),
        };
        return (drift::swing(range), source);
    }
    let source = crate::losses::assumed(cx, meta, param);
    (cx.param(meta, param), source)
}

/// A share of full scale to two digits: `0.2 %`, `12 ppm`
pub(super) fn share_text(share: f64) -> String {
    let (value, unit) = if share < 1e-4 {
        (share * 1e6, "ppm")
    } else {
        (share * 100.0, "%")
    };
    let rounded: f64 = format!("{value:.1e}").parse().unwrap_or(value);
    format!("{rounded} {unit}")
}

/// What a quantity is called in a message
pub(super) fn quantity_name(quantity: Quantity) -> &'static str {
    match quantity {
        Quantity::Error => "error",
        Quantity::Drift => "drift with temperature",
        Quantity::Noise => "noise below 10 Hz",
    }
}

/// Adds the figures that a contribution was computed from as facts and inputs
pub(super) fn with_figures<'c, 'a>(
    cx: &Ctx,
    finding: FindingBuilder<'c, 'a>,
    used: &[Used],
) -> FindingBuilder<'c, 'a> {
    used.iter().fold(finding, |f, u| {
        let name = format!(
            "{} {}{}",
            cx.board().part(u.part).designator,
            u.figure,
            if u.typical { " (typical)" } else { "" }
        );
        let text = figure_text(u);
        let source = match &u.doc {
            Some(doc) => datasheet(doc),
            None => Provenance::Derived {
                rule: "passive technology".to_owned(),
            },
        };
        f.fact(name.clone(), text, source).input(name, u.value)
    })
}

/// A figure with its unit
fn figure_text(used: &Used) -> String {
    match used.figure {
        "offset_voltage" | "noise_low_frequency" | "adc_noise" => format_si(used.value, Unit::Volt),
        "offset_drift" => format!("{}/K", format_si(used.value, Unit::Volt)),
        "gain_drift" | "reference_drift" | "tcr" => format!("{}/K", share_text(used.value)),
        _ => share_text(used.value),
    }
}

#[cfg(test)]
mod tests {
    use super::share_text;

    #[test]
    fn shares_to_two_digits() {
        assert_eq!(share_text(0.002), "0.2 %");
        assert_eq!(share_text(2.5e-4), "0.025 %");
        assert_eq!(share_text(1.234e-5), "12 ppm");
    }
}
