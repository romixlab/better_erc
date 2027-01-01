//! `SEQ-11` Supervisor threshold wrong for its rail or load

use super::seq_7::joined;
use super::supervision::Guard;
use crate::clk::is_reset_input;
use crate::component::SAME_REL;
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::rate::rate_11_supply::{own_ground, part_number, pin_limits};
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::power_tree::{ConverterKind, Span};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Seq11;

static META: CheckMeta = CheckMeta {
    id: "SEQ-11",
    category: "SEQ",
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
    params: &[],
};

impl Check for Seq11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The supervisors whose threshold reaches into the tolerance of the rail they watch, an error, and those that let
    /// the rail fall below the lowest supply of a part they reset
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(watch) = Watch::of(cx, part) else {
                continue;
            };
            out.extend(watch.trips(cx));
            out.extend(watch.misses(cx));
        }
        out
    }
}

/// What a supervisor compares with its threshold
struct Watch<'c> {
    guard: Guard,
    rail: NetId,
    divider: Option<Divider>,
    figure: &'c Figure,
    /// The rail voltages between which the reset comes, V
    low: f64,
    high: f64,
}

/// A part that the supervisor resets or protects, with the lowest supply its datasheet allows
struct Load {
    part: PartId,
    volts: f64,
    source: Provenance,
}

impl<'c> Watch<'c> {
    /// `None` without a threshold in the part data, or when it is not known which rail it holds for
    fn of(cx: &'c Ctx, part: PartId) -> Option<Watch<'c>> {
        let entry = cx.part_data().get(part)?;
        let data = entry.data.supervisor.as_ref()?;
        let figure = entry.data.figures.get("reset_threshold")?;
        let (low, high) = (figure.min?, figure.max?);
        if own_ground(cx, part)?.1.is_some() {
            return None;
        }
        let pins = match &data.sense {
            Some(name) => named_pins(cx.view(), part, std::slice::from_ref(name)),
            None => {
                let is_supply = |u: PinUse| u == PinUse::Supply;
                cx.pins().of_part(cx.view(), part, is_supply).collect()
            }
        };
        let [pin] = pins[..] else {
            return None;
        };
        let net = cx.board().pin(pin).net?;
        let guard = Guard::of(cx, part)?;
        let mut watch = Watch {
            guard,
            rail: net,
            divider: None,
            figure,
            low,
            high,
        };
        if cx.power().is_rail(net) {
            return Some(watch);
        }
        let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
        if !divider.branches.is_empty() || !cx.power().is_rail(divider.top.end) {
            return None;
        }
        watch.rail = divider.top.end;
        watch.low *= divider.coefficient();
        watch.high *= divider.coefficient();
        watch.divider = Some(divider);
        Some(watch)
    }

    /// The finding on a threshold that the rail reaches while it is right. One inside the range of a rail that no
    /// regulator holds, such as a battery, is there on purpose, unless the rail never gets above it.
    fn trips(&self, cx: &Ctx) -> Option<Finding> {
        let voltage = cx.power_tree().voltage(self.rail)?;
        let span = voltage.value.0;
        let is_regulated = joined(cx, self.rail).into_iter().any(|net| {
            cx.power_tree().made_by(net).is_some_and(|c| {
                !matches!(c.kind, ConverterKind::LoadSwitch | ConverterKind::Charger)
            })
        });
        let over = |limit: f64, rail: f64| limit > rail * (1.0 + SAME_REL);
        let is_held = over(self.low, span.max);
        if !is_held && !(is_regulated && over(self.high, span.min)) {
            return None;
        }
        let who = &cx.board().part(self.guard.part).designator;
        let rail = &cx.board().net(self.rail).name;
        let message = if is_held {
            format!(
                "{who} ({}) holds its reset until {rail} is above {}, and {rail} never gets above {}",
                part_number(cx, self.guard.part),
                volts(self.low),
                volts(span.max)
            )
        } else {
            format!(
                "{who} ({}) may reset at up to {}, and {rail} may be as low as {} while it is right",
                part_number(cx, self.guard.part),
                volts(self.high),
                volts(span.min)
            )
        };
        let text = range(span);
        Some(
            self.stated(cx)
                .severity(Severity::Error)
                .message(message)
                .fact(format!("{rail} voltage"), &text, voltage.source.clone())
                .input(format!("net {rail}"), &text)
                .fix("the variant with the next lower threshold, or a rail with a closer tolerance")
                .build(),
        )
    }

    /// The finding on parts that the rail may leave below their lowest supply without a reset. A suggestion when only
    /// the tolerance of the threshold lets it.
    fn misses(&self, cx: &Ctx) -> Option<Finding> {
        let nets = self.reset_nets(cx);
        let under = |v: f64, load: &Load| v < load.volts * (1.0 - SAME_REL);
        let mut loads = self.loads(cx, &nets);
        loads.retain(|load| under(self.low, load) && !self.is_covered(cx, &nets, load.volts));
        let highest = loads.iter().max_by(|a, b| a.volts.total_cmp(&b.volts))?;
        let b = cx.board();
        let factor = self.divider.as_ref().map_or(1.0, Divider::coefficient);
        let typical = self.figure.typ.map_or(self.low, |typ| typ * factor);
        let wants: Vec<String> = loads
            .iter()
            .map(|load| {
                let who = &b.part(load.part).designator;
                format!("{who} needs {}", volts(load.volts))
            })
            .collect();
        let mut f = self.stated(cx);
        if !under(typical, highest) {
            f = f.severity(Severity::Suggestion);
        }
        f = f
            .related_parts(loads.iter().map(|load| load.part))
            .message(format!(
                "{} ({}) lets {} fall to {} before it resets, and {}",
                b.part(self.guard.part).designator,
                part_number(cx, self.guard.part),
                b.net(self.rail).name,
                volts(self.low),
                and_list(&wants)
            ));
        for load in &loads {
            let name = format!("{} lowest supply", b.part(load.part).designator);
            f = f
                .fact(&name, volts(load.volts), load.source.clone())
                .input(name, load.volts);
        }
        Some(
            f.fix("the variant whose lowest threshold is above what every part on the rail needs")
                .build(),
        )
    }

    fn stated<'b, 'a>(&self, cx: &'b Ctx<'a>) -> FindingBuilder<'b, 'a> {
        let who = &cx.board().part(self.guard.part).designator;
        let text = format!("{} to {}", volts(self.low), volts(self.high));
        let mut f = cx
            .finding(&META)
            .part(self.guard.part)
            .net(self.rail)
            .fact(
                format!("{who} reset threshold"),
                &text,
                Provenance::Datasheet {
                    doc: self.figure.doc.clone(),
                },
            )
            .input("reset_threshold", &text);
        if let Some(divider) = &self.divider {
            let parts: BTreeSet<PartId> = divider.parts().into_iter().collect();
            f = f.related_parts(parts.iter().copied()).fact(
                "divider",
                format!("{:.4}", divider.ratio()),
                Provenance::Derived {
                    rule: format!("the values of {}", designators(cx, parts)),
                },
            );
        }
        f
    }

    /// The nets that the outputs act on, resistors in series passed
    fn reset_nets(&self, cx: &Ctx) -> BTreeSet<NetId> {
        let b = cx.board();
        let own = self.guard.outputs.iter().filter_map(|p| b.pin(*p).net);
        let own: Vec<NetId> = own.filter(|n| !cx.power().is_power_net(*n)).collect();
        let mut nets = crate::required::joined(cx, own, true);
        nets.retain(|net| !cx.power().is_power_net(*net));
        nets
    }

    /// The parts on the watched rail that the reset acts on, and the memories there that such a part writes to
    fn loads(&self, cx: &Ctx, nets: &BTreeSet<NetId>) -> Vec<Load> {
        let b = cx.board();
        let resets = nets.iter().flat_map(|net| net_pins(b, *net));
        let mut parts: BTreeSet<PartId> = resets
            .filter(|pin| is_reset_input(cx, *pin))
            .map(|pin| b.pin(pin).part)
            .filter(|part| *part != self.guard.part)
            .collect();
        let writers = parts.iter().copied();
        let writers = writers.filter(|part| cx.classes().get(*part).is_programmable());
        let signals: BTreeSet<NetId> = writers.flat_map(|part| signals(cx, part)).collect();
        let memories = signals.iter().flat_map(|net| net_pins(b, *net));
        let memories = memories.map(|pin| b.pin(pin).part).filter(|part| {
            let class = cx.classes().get(*part);
            cx.fitted(*part) && matches!(class, PartClass::Memory { .. })
        });
        parts.extend(memories);
        let rail = joined(cx, self.rail);
        parts
            .into_iter()
            .filter_map(|part| load(cx, part, &rail))
            .collect()
    }

    /// Whether something else on the reset may act before the rail falls below `need`: an output of another part whose
    /// threshold is not known, or is high enough
    fn is_covered(&self, cx: &Ctx, nets: &BTreeSet<NetId>, need: f64) -> bool {
        let b = cx.board();
        let pins = nets.iter().flat_map(|net| net_pins(b, *net));
        let others: BTreeSet<PartId> = pins
            .filter(|pin| {
                let part = b.pin(*pin).part;
                let class = cx.classes().get(part);
                part != self.guard.part
                    && cx.fitted(part)
                    && class.is_ic()
                    && !class.is_programmable()
                    && !is_reset_input(cx, *pin)
            })
            .map(|pin| b.pin(pin).part)
            .collect();
        others.into_iter().any(|part| {
            let own = joined(cx, self.rail);
            let watch = Watch::of(cx, part).filter(|w| own.contains(&w.rail));
            watch.is_none_or(|w| w.low >= need)
        })
    }
}

/// The nets of a part that are no supply and no ground
fn signals(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    let nets = b.part(part).pins.iter().filter_map(|pin| b.pin(*pin).net);
    nets.filter(|net| !cx.power().is_power_net(*net)).collect()
}

/// The highest of the lowest supplies that the datasheet states for the pins of a part on `rail`
fn load(cx: &Ctx, part: PartId, rail: &BTreeSet<NetId>) -> Option<Load> {
    if own_ground(cx, part)?.1.is_some() {
        return None;
    }
    let pins = cx.pins().of_part(cx.view(), part, |u| u == PinUse::Supply);
    let limits = pins
        .filter(|pin| cx.board().pin(*pin).net.is_some_and(|n| rail.contains(&n)))
        .filter_map(|pin| pin_limits(cx, pin).min);
    let limit = limits.max_by(|a, b| a.volts.total_cmp(&b.volts))?;
    Some(Load {
        part,
        volts: limit.volts,
        source: limit.source,
    })
}

fn volts(v: f64) -> String {
    format_si(v, Unit::Volt)
}

/// `3.235 V to 3.367 V`, or the one voltage of an exact span
pub(super) fn range(span: Span) -> String {
    if span.min < span.max {
        format!("{} to {}", volts(span.min), volts(span.max))
    } else {
        volts(span.nominal)
    }
}

inventory::submit!(Registered(&Seq11));

#[cfg(test)]
mod tests {
    #[test]
    fn thresholds_against_rails_and_loads() {
        // U2's 2.93 V variant holds the 2.5 V controller in reset for good; U5 reaches into the 3.3 V of a regulator
        // through its divider; U8 lets the rail fall below the 2.7 V of the flash beside its controller. Right: U11,
        // and U14 whose reset another supervisor of unknown threshold holds too
        let found = crate::testing::fingerprints(&super::Seq11, "seq-11_supervisor_threshold");
        assert_eq!(
            found,
            [
                "SEQ-11:net +2V5|part U2",
                "SEQ-11:net +3V3_B|part U5",
                "SEQ-11:net +3V3_C|part U8",
            ],
            "{found:?}"
        );
    }
}
