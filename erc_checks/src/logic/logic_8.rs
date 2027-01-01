//! `LOGIC-8` Active-low signal wired to an active-high pin or reverse

use crate::meta::*;
use crate::pin_data::pin_data;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::names::{Polarity, Sense, base, mismatch, polarity};
use erc_model::part_data::{ActiveMeaning, StrapLevel};
use erc_model::{EcadPinType, NetId, NetKind, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Logic8;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-8",
    category: "LOGIC",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Variant],
    overlaps: &[],
    params: &[],
};

fn shown(p: Polarity) -> &'static str {
    if p.active_low {
        "active low"
    } else {
        "active high"
    }
}

impl Check for Logic8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On each net, the output pins (output, open collector or emitter, tri-state) and the input pins of fitted
    /// parts that state a polarity, by the part data or by their names (`~{RESET}`, `PGOOD`, `INT_N`); when no output
    /// states one, the net's own name stands for the driver. A driver and an input whose polarities disagree, with the
    /// sense of their words taken into account (`PG` into `~SHDN` agrees, `PGOOD` into `~EN` does not), is a finding:
    /// on one net there is no inverter between them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        (0..b.nets.len())
            .map(NetId::from_index)
            .filter(|n| b.net(*n).kind != NetKind::Power)
            .filter_map(|n| on_net(cx, n))
            .collect()
    }
}

/// A pin with the polarity of its signal
struct Signal {
    pin: PinId,
    polarity: Polarity,
    drives: bool,
    /// The part data that states the polarity; `None` when the name of the pin does
    source: Option<Provenance>,
}

impl Signal {
    fn of(cx: &Ctx, pin: PinId) -> Option<Self> {
        if let Some((data, source)) = pin_data(cx, pin, |data| data.active.is_some())
            && let Some(active) = &data.active
        {
            return Some(Self {
                pin,
                polarity: Polarity {
                    active_low: active.level == StrapLevel::Low,
                    word: None,
                    sense: Some(match active.means {
                        ActiveMeaning::Go => Sense::Go,
                        ActiveMeaning::Stop => Sense::Stop,
                    }),
                },
                drives: active.drives,
                source: Some(source),
            });
        }
        let inst = cx.board().pin(pin);
        let drives = match inst.etype.get()? {
            EcadPinType::Output
            | EcadPinType::OpenCollector
            | EcadPinType::OpenEmitter
            | EcadPinType::TriState => true,
            EcadPinType::Input => false,
            _ => return None,
        };
        Some(Self {
            pin,
            polarity: polarity(inst.function_text())?,
            drives,
            source: None,
        })
    }

    fn text(&self, cx: &Ctx) -> String {
        let b = cx.board();
        format!(
            "{} {} ({})",
            b.pin_name(self.pin),
            b.pin(self.pin).name,
            shown(self.polarity)
        )
    }
}

fn on_net(cx: &Ctx, n: NetId) -> Option<Finding> {
    let b = cx.board();
    let net = b.net(n);
    let (drivers, inputs): (Vec<Signal>, Vec<Signal>) = net_pins(b, n)
        .filter(|p| cx.fitted(b.pin(*p).part))
        .filter_map(|p| Signal::of(cx, p))
        .partition(|signal| signal.drives);
    let mut pairs = Vec::new();
    let mut involved: Vec<&Signal> = Vec::new();
    if drivers.is_empty() {
        let named = (net.kind == NetKind::Named).then(|| polarity(base(&net.name)))??;
        for to in inputs.iter().filter(|to| mismatch(named, to.polarity)) {
            let what = format!("net name {} ({})", net.name, shown(named));
            pairs.push(format!("{what} into {}", to.text(cx)));
            involved.push(to);
        }
    }
    for from in &drivers {
        for to in &inputs {
            if mismatch(from.polarity, to.polarity) {
                pairs.push(format!("{} into {}", from.text(cx), to.text(cx)));
                involved.extend([from, to]);
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let mut f = cx
        .finding(&META)
        .net(n)
        .parts(involved.iter().map(|signal| b.pin(signal.pin).part))
        .related_pins(involved.iter().map(|signal| signal.pin))
        .message(format!("{}: {}", net.name, pairs.join("; ")))
        .fix("fix the wiring, add an inverter, or rename so the polarity is visible");
    let mut told = BTreeSet::new();
    for signal in involved {
        if let Some(source) = &signal.source
            && told.insert(signal.pin)
        {
            f = f.fact(
                b.pin_name(signal.pin),
                shown(signal.polarity),
                source.clone(),
            );
        }
    }
    Some(f.build())
}

inventory::submit!(Registered(&Logic8));

#[cfg(test)]
mod tests {
    #[test]
    fn polarity_mismatches() {
        // U1 PGOOD into U2 ~EN (mismatch); U1 PG into U3 ~SHDN (as meant); U4 ~RESET into U5 RESET (mismatch);
        // ~HUB_RESET from a GPIO (net name) into U6 RESET (mismatch); U7 ~INT into U8 ~IRQ (fine)
        assert_eq!(
            crate::testing::fingerprints(&super::Logic8, "logic-8_polarity"),
            [
                "LOGIC-8:net /HUB_RESET_N|part U6",
                "LOGIC-8:net /PG_A|part U1|part U2",
                "LOGIC-8:net /RST_B|part U4|part U5"
            ]
        );
    }

    #[test]
    fn polarity_from_part_data() {
        // PRTPWR1 of the hub U1 into EN of U2, which is active low, and the active-high FAULT of U4 into OCS_N2. Right:
        // FAULT of U2 into OCS_N1, and PRTPWR2 into EN of U3, which is active high
        assert_eq!(
            crate::testing::fingerprints(&super::Logic8, "logic-8_port_power"),
            [
                "LOGIC-8:net /FAULT_B|part U1|part U4",
                "LOGIC-8:net /PWR_A|part U1|part U2"
            ]
        );
    }
}
