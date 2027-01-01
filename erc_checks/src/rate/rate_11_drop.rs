//! What a part in series with a supply takes off its voltage, for `RATE-11` and `RATE-12`: a bead, an inductor, a
//! resistor, a transistor or a load switch of known resistance, at the current the project states.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::losses::{Stated, about, datasheet, output_current, series_current, switched_current};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::{ConverterKind, VoltageBy};
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// The voltage lost in a part in front of a net
pub(super) struct SeriesDrop {
    part: PartId,
    current: Stated,
    ohms: f64,
    /// What states the resistance
    source: Provenance,
}

impl SeriesDrop {
    /// The part in series in front of a net. `None` when the voltage is stated or made at the net itself, when the
    /// project states no current, and when the resistance or the way of the current is not known.
    pub(super) fn in_front_of(cx: &Ctx, net: NetId) -> Option<SeriesDrop> {
        match cx.power_tree().voltage(net)?.value.1 {
            VoltageBy::Name | VoltageBy::Passed(_) => {}
            VoltageBy::Project | VoltageBy::FixedOutput(_) | VoltageBy::Divider(_) => return None,
        }
        load_switch(cx, net).or_else(|| {
            let parts: BTreeSet<PartId> = cx
                .conduction()
                .edges_at(net)
                .filter(|e| cx.power().is_power_net(e.far(net)))
                .map(|e| e.part)
                .collect();
            parts.into_iter().find_map(|part| series(cx, part, net))
        })
    }

    pub(super) fn volts(&self) -> f64 {
        self.current.amperes * self.ohms
    }

    /// `, 90 mV of which it loses in FB1`
    pub(super) fn describe(&self, cx: &Ctx) -> String {
        format!(
            ", with {} lost in {}",
            about(self.volts(), Unit::Volt),
            cx.board().part(self.part).designator
        )
    }

    /// Adds the resistance and the current to a finding's facts and inputs
    pub(super) fn state<'c, 'f>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'f>,
    ) -> FindingBuilder<'c, 'f> {
        let name = format!("{} resistance", cx.board().part(self.part).designator);
        let f = f
            .related_parts([self.part])
            .fact(
                name.as_str(),
                about(self.ohms, Unit::Ohm),
                self.source.clone(),
            )
            .input(name, self.ohms);
        self.current.state(cx, f)
    }
}

/// The load switch whose output the net is
fn load_switch(cx: &Ctx, net: NetId) -> Option<SeriesDrop> {
    let switch = cx
        .power_tree()
        .made_by(net)
        .filter(|c| c.kind == ConverterKind::LoadSwitch)?;
    let figure = cx
        .part_data()
        .get(switch.part)?
        .data
        .figures
        .get("on_resistance")?;
    Some(SeriesDrop {
        part: switch.part,
        current: output_current(cx, switch.part, net)?,
        ohms: figure.max?,
        source: datasheet(figure),
    })
}

/// A part with two ends in the supply, or a transistor, that feeds the net
fn series(cx: &Ctx, part: PartId, net: NetId) -> Option<SeriesDrop> {
    let element = cx
        .conduction()
        .edges_at(net)
        .find(|e| e.part == part)?
        .element;
    let (ohms, source) = match element {
        Element::Resistor(Some(ohms)) => {
            let rule = "the resistor's value".to_owned();
            (ohms, Provenance::Derived { rule })
        }
        Element::Ferrite | Element::Inductor => {
            let stated = cx.passive_tech().get(part)?.best(PassiveParam::Dcr)?;
            (stated.value().number()?, stated.fact.source.clone())
        }
        // The gate voltage is not looked at: the lowest of the guaranteed figures is the one that is never too high
        Element::Transistor { .. } => {
            let figures = &cx.part_data().get(part)?.data.figures;
            let (ohms, figure) = ["rds_on", "rds_on_4v5", "rds_on_10v"]
                .iter()
                .filter_map(|key| figures.get(*key))
                .filter_map(|figure| Some((figure.max?, figure)))
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            (ohms, datasheet(figure))
        }
        _ => return None,
    };
    let through = match element {
        Element::Transistor { .. } => switched_current(cx, part)?,
        _ => series_current(cx, part)?,
    };
    (ohms > 0.0 && through.to == net).then_some(SeriesDrop {
        part,
        current: through.stated,
        ohms,
        source,
    })
}
