//! A converter that turns itself off and on again in a loop, because the source of its input sags under its load: shared
//! by `BAT-6` and `PIN-16`.
//!
//! The input falls by the load's current times the resistance of the source. The lockout, or the divider on the enable,
//! turns the converter off; without the load the input rises by the same voltage. When that is more than the hysteresis,
//! the converter turns on again and the input sags once more. Only stated figures count: the current and the source's
//! resistance from the project file, the voltage of the input, and the hysteresis from the part data.

use super::designators;
use super::pin_16::divider;
use super::power_input::{InputKind, PowerInput};
use crate::losses::{Stated, about, datasheet, net_current};
use crate::meta::CheckMeta;
use crate::project_file::nets::{NetUse, toml_key};
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind, Span};
use erc_model::part_data::Figure;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// Where a converter turns off as its input falls, and how far the input has to rise to turn it on again
struct TurnOff<'c> {
    /// Volts at the input
    stop: f64,
    /// Volts at the input
    hysteresis: f64,
    /// The hysteresis that the part data gives, volts at the input or at the enable
    given: f64,
    figure: &'c Figure,
    /// The divider on the enable; empty for the converter's own lockout
    divider: BTreeSet<PartId>,
}

/// A converter that its source cannot keep on
pub(crate) struct RestartLoop<'c> {
    part: PartId,
    /// The converter's input
    net: NetId,
    turn_off: TurnOff<'c>,
    current: Stated,
    ohms: f64,
    /// The net whose source resistance is stated
    source: NetId,
}

/// Whether an input is a battery: the part, or a connector on a net that the project calls one
pub(crate) fn is_battery(cx: &Ctx, input: &PowerInput) -> bool {
    input.kind == InputKind::Battery
        || cx
            .project_net(input.port.net)
            .is_some_and(|facts| facts.kind == Some(NetUse::Battery))
}

impl<'c> RestartLoop<'c> {
    /// `None` when the converter is not on the input, when a figure is missing, when another converter on the input
    /// takes a part of the current, and when the input does not fall to the turn-off voltage
    pub(crate) fn of(
        cx: &'c Ctx,
        input: &PowerInput,
        converter: &Converter,
    ) -> Option<RestartLoop<'c>> {
        if !takes_power(converter) {
            return None;
        }
        let net = converter
            .power_input
            .filter(|n| input.reached.contains_key(n))?;
        let (source, ohms) = [net, input.port.net]
            .into_iter()
            .find_map(|n| Some((n, cx.project_net(n)?.source_resistance?)))?;
        let current = net_current(cx, net).or_else(|| net_current(cx, input.port.net))?;
        let is_shared = cx.power_tree().converters.iter().any(|other| {
            other.part != converter.part
                && takes_power(other)
                && other.inputs.iter().any(|n| input.reached.contains_key(n))
        });
        if is_shared {
            return None;
        }
        let turn_off = TurnOff::of(cx, input, net, converter)?;
        let sag = current.amperes * ohms;
        let Span { min, max, .. } = cx
            .power_tree()
            .voltage(net)
            .or_else(|| cx.power_tree().voltage(input.port.net))?
            .value
            .0;
        let gets_there = min - sag <= turn_off.stop && max > turn_off.stop + turn_off.hysteresis;
        (gets_there && sag > turn_off.hysteresis).then_some(RestartLoop {
            part: converter.part,
            net,
            turn_off,
            current,
            ohms,
            source,
        })
    }

    pub(crate) fn finding(&self, cx: &Ctx, meta: &'static CheckMeta) -> Finding {
        let b = cx.board();
        let who = &b.part(self.part).designator;
        let input = &b.net(self.net).name;
        let volts = |v: f64| about(v, Unit::Volt);
        let sag = self.current.amperes * self.ohms;
        let TurnOff {
            stop,
            hysteresis,
            given,
            figure,
            divider,
        } = &self.turn_off;
        let by = if divider.is_empty() {
            "its undervoltage lockout".to_owned()
        } else {
            format!(
                "the divider {} on its enable",
                designators(cx, divider.iter().copied())
            )
        };
        let f = cx
            .finding(meta)
            .part(self.part)
            .net(self.net)
            .related_parts(divider.iter().copied())
            .message(format!(
                "{who} turns off by {by} when {input} falls to about {}, and on again {} above: without its load {input} rises by {}, so {who} starts, sags and stops in a loop",
                volts(*stop),
                volts(*hysteresis),
                volts(sag),
            ))
            .fact(
                format!("{} source resistance", b.net(self.source).name),
                about(self.ohms, Unit::Ohm),
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!(
                        "nets.{}.source_resistance",
                        toml_key(primary_name(&b.net(self.source).name))
                    ),
                },
            )
            .fact(
                format!("{who} hysteresis"),
                volts(*given),
                datasheet(figure),
            )
            .fact(
                format!("current of {who}"),
                "all of the stated current",
                Provenance::Assumed {
                    rule: "the one converter on an input takes the current stated for it".to_owned(),
                },
            )
            .input("source_resistance", self.ohms)
            .input("stop", volts(*stop))
            .input("hysteresis", volts(*hysteresis));
        self.current
            .state(cx, f)
            .fix("more hysteresis than the sag, by a divider with a resistor from the output or by a supervisor, or a lockout that stays off until the source is charged or replaced; less resistance in the source")
            .build()
    }
}

/// Whether the converter loads the input by what it makes
fn takes_power(converter: &Converter) -> bool {
    !matches!(
        converter.kind,
        ConverterKind::Charger | ConverterKind::LoadSwitch
    )
}

impl<'c> TurnOff<'c> {
    /// `None` when something else than the input decides, when a figure is missing, and when it is not clear whether the
    /// enable or the lockout acts first
    fn of(
        cx: &'c Ctx,
        input: &PowerInput,
        net: NetId,
        converter: &Converter,
    ) -> Option<TurnOff<'c>> {
        let figures = &cx.part_data().get(converter.part)?.data.figures;
        let on_enable = match converter.enable {
            None => None,
            Some(_) => divider(cx, input, net, converter)?,
        };
        let lockout = figures.get("uvlo").and_then(|f| f.max);
        let Some((start, divider)) = on_enable else {
            let figure = figures.get("uvlo_hysteresis")?;
            let given = figure.max.or(figure.typ)?;
            return Some(TurnOff {
                stop: lockout?,
                hysteresis: given,
                given,
                figure,
                divider: BTreeSet::new(),
            });
        };
        let figure = figures.get("enable_hysteresis")?;
        // From the enable pin to the input
        let given = figure.max.or(figure.typ)?;
        let hysteresis = given * start / divider.threshold.value;
        let stop = start - hysteresis;
        // A part is on at the lowest input that it is specified for
        let own = lockout.or_else(|| figures.get("vin")?.min)?;
        (stop > own).then_some(TurnOff {
            stop,
            hysteresis,
            given,
            figure,
            divider: divider.parts,
        })
    }
}
