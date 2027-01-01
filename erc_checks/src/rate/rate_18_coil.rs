//! The voltage across the relay coils for `RATE-18`: high enough to pull in, and not above what the coil stands.

use super::diode_source::{Toward, rail_facts};
use super::rate_11_supply::part_number;
use super::rate_18::Coil;
use crate::component::SAME_REL;
use crate::finding::FindingBuilder;
use crate::losses::about;
use crate::meta::CheckMeta;
use crate::{Ctx, Finding};
use erc_model::part_data::Figure;
use erc_model::{NetId, Unit};

/// The parameter with the share by which the voltage has to exceed the pick-up voltage
pub(super) const MARGIN: &str = "pick_up_margin";

/// The findings on one coil with a known supply across it
pub(super) fn voltage(
    cx: &Ctx,
    meta: &'static CheckMeta,
    coil: &Coil,
    supply: NetId,
) -> Vec<Finding> {
    let Some(rail) = cx.power_tree().voltage(supply) else {
        return Vec::new();
    };
    let span = rail.value.0;
    let margin = cx.param(meta, MARGIN);
    let mut out = Vec::new();
    if let Some((figure, volts)) = bound(coil.pick_up.as_ref()) {
        let wanted = volts * (1.0 + margin);
        if span.min < wanted * (1.0 - SAME_REL) {
            let message = format!(
                "gets {} from {}, below the {} it takes to pull in for certain ({} with a margin of {:.0} %)",
                about(span.min, Unit::Volt),
                cx.board().net(supply).name,
                about(wanted, Unit::Volt),
                about(volts, Unit::Volt),
                margin * 100.0
            );
            let miss = Miss {
                figure,
                volts,
                name: "pick-up voltage",
                toward: Toward::Low,
                fix: "a relay with a lower coil voltage, or a higher supply for the coil",
            };
            out.push(
                miss.finding(cx, meta, coil, supply, &message)
                    .fact(
                        "margin",
                        format!("{:.0} %", margin * 100.0),
                        cx.param_source(meta, MARGIN),
                    )
                    .input(MARGIN, margin)
                    .build(),
            );
        }
    }
    if let Some((figure, volts)) = bound(coil.highest.as_ref())
        && span.max > volts * (1.0 + SAME_REL)
    {
        let message = format!(
            "gets up to {} from {}, above the {} that its datasheet gives for the coil",
            about(span.max, Unit::Volt),
            cx.board().net(supply).name,
            about(volts, Unit::Volt)
        );
        let miss = Miss {
            figure,
            volts,
            name: "highest coil voltage",
            toward: Toward::High,
            fix: "a relay with a higher coil voltage, or a lower supply for the coil",
        };
        out.push(miss.finding(cx, meta, coil, supply, &message).build());
    }
    out
}

/// A figure with its guaranteed highest value
fn bound(figure: Option<&Figure>) -> Option<(&Figure, f64)> {
    let figure = figure?;
    Some((figure, figure.max?))
}

/// A limit of a coil that its supply does not keep
struct Miss<'a> {
    figure: &'a Figure,
    volts: f64,
    name: &'static str,
    /// The end of the supply's range that misses it
    toward: Toward,
    fix: &'static str,
}

impl Miss<'_> {
    fn finding<'c, 'f>(
        self,
        cx: &'c Ctx<'f>,
        meta: &'static CheckMeta,
        coil: &Coil,
        supply: NetId,
        message: &str,
    ) -> FindingBuilder<'c, 'f> {
        let reference = &cx.board().part(coil.part).designator;
        let finding = cx
            .finding(meta)
            .part(coil.part)
            .net(supply)
            .message(format!(
                "{reference} ({}) {message}",
                part_number(cx, coil.part)
            ))
            .fix(self.fix);
        rail_facts(cx, finding, [(supply, self.toward)])
            .fact(
                format!("{reference} {}", self.name),
                format!("{} ({})", about(self.volts, Unit::Volt), self.figure.doc),
                coil.source.clone(),
            )
            .input(self.name, self.volts)
    }
}
