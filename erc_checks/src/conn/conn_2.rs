//! `CONN-2` GPIO straight to a connector without series protection

use super::{connectors, contacts};
use crate::board_facts::{Damage, Fact, FactRules, Follows, are_to_host};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::{is_high_speed_lane, is_mipi_lane, usb_data};
use erc_analysis::names::diff_half;
use erc_model::class::ConnectorKind;
use erc_model::{EcadPinType, NetId, PartClass, PinId};
use std::collections::BTreeMap;

pub struct Conn2;

static META: CheckMeta = CheckMeta {
    id: "CONN-2",
    category: "CONN",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::UnlessHost("no cable from outside brings a fault to the connector"),
    follows: &[Follows::toned_where(
        Fact::HostBoard,
        "at a connector to the host",
        "the connector joins two boards of one product, and the host board has the protection of what leaves it",
    )],
};

/// A logic pin of an MCU, SoC, FPGA or logic IC: not a supply pin
fn logic_pin(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    let class = cx.classes().get(p.part);
    cx.fitted(p.part)
        && (class.is_programmable() || matches!(class, PartClass::Logic { .. }))
        && !matches!(
            p.etype.get(),
            Some(EcadPinType::PowerIn | EcadPinType::PowerOut | EcadPinType::NoConnect)
        )
}

/// A net of an interface that cannot take a series resistor: a differential pair by its name, USB data, a
/// multi-gigabit or MIPI lane by a pin or net name, or a net class that names one
fn exempt(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let name = &b.net(net).name;
    let class = b
        .net(net)
        .class
        .get()
        .map(|c| c.to_uppercase())
        .unwrap_or_default();
    diff_half(name).is_some()
        || is_high_speed_lane(name)
        || is_mipi_lane(name)
        || ["USB", "ETH", "HDMI", "PCIE", "LVDS", "MIPI", "DIFF"]
            .iter()
            .any(|w| class.contains(w))
        || net_pins(b, net).any(|p| {
            let n = &b.pin(p).name;
            usb_data(n).is_some() || is_high_speed_lane(n) || is_mipi_lane(n)
        })
}

impl Check for Conn2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// A connector pin on the same net as a logic pin of an MCU, SoC, FPGA or logic IC: nothing in series between
    /// them. Rails, grounds, interfaces that cannot take a series part and memory card sockets are left out: no
    /// cable brings a fault to a card, and its clocked lines stand no 100 Ω (`CONN-1` asks for their ESD diodes).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for part in connectors(cx) {
            if cx.classes().get(part)
                == (PartClass::Connector {
                    kind: Some(ConnectorKind::Card),
                })
            {
                continue;
            }
            for (pin, net) in contacts(cx, part) {
                if !power.is_power_net(net) {
                    by_net.entry(net).or_default().push(pin);
                }
            }
        }
        let mut out = Vec::new();
        for (net, conn_pins) in by_net {
            let ics: Vec<PinId> = net_pins(b, net).filter(|p| logic_pin(cx, *p)).collect();
            if ics.is_empty() || exempt(cx, net) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .net(net)
                    .pins(conn_pins.iter().chain(&ics).copied())
                    .message(format!(
                        "{} goes straight from {} to {} with nothing in series: a fault on the cable drives the pin's clamp diodes",
                        b.net(net).name,
                        pin_list(cx, &conn_pins),
                        pin_list(cx, &ics)
                    ))
                    .follows(
                        Fact::HostBoard,
                        are_to_host(cx, conn_pins.iter().map(|p| b.pin(*p).part)),
                    )
                    .fix("100 Ω-1 kΩ in series near the connector, behind the TVS, sized from the worst fault voltage and the pin's injection limit; a buffer with Ioff for lines that need drive")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Conn2));

#[cfg(test)]
mod tests {
    #[test]
    fn gpio_on_header() {
        let found = crate::testing::fingerprints(&super::Conn2, "conn-2_gpio_protection");
        assert_eq!(
            found,
            [
                "CONN-2:net /IO_A|pin J1.2|pin U1.3",
                "CONN-2:net /IO_C|pin J1.4|pin U1.5",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn card_sockets_take_no_cable() {
        // Right: J1 is a microSD socket; J2 is a header on the same MCU
        assert_eq!(
            crate::testing::fingerprints(&super::Conn2, "conn-2_card_socket"),
            ["CONN-2:net /IO_A|pin J2.1|pin U1.4"]
        );
    }
}
