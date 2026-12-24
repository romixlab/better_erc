//! `WIRE-1` Net with a single pin

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::names::normalised;
use erc_model::{EcadPinType, NetId, NetKind, PartId, PinId, Provenance};
use std::collections::BTreeMap;

pub struct Wire1;

static META: CheckMeta = CheckMeta {
    id: "WIRE-1",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph],
    overlaps: &[],
    params: &[],
};

impl Check for Wire1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Nets a label names that reach one component pin (not one under a no-connect flag); auto-named nets of
    /// unconnected pins are one-pin nets on purpose. The spare pins of one part are one finding. A net stays on its
    /// own when its pin is an input or a supply pin (IO-1 and RAIL-1 judge those), or when its name differs from
    /// another's only in case, separators or markers (WIRE-2), which the finding names.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        let mut spare: BTreeMap<PartId, Vec<(NetId, PinId)>> = BTreeMap::new();
        for i in 0..b.nets.len() {
            let net = NetId::from_index(i);
            let n = b.net(net);
            if n.kind != NetKind::Named {
                continue;
            }
            let pins: Vec<_> = net_pins(b, net).collect();
            let [pin] = pins[..] else { continue };
            if b.pin(pin).no_connect {
                continue;
            }
            let key = normalised(&n.name);
            let similar = b.nets.iter().enumerate().find(|(j, m)| {
                *j != i
                    && matches!(m.kind, NetKind::Named | NetKind::Power)
                    && normalised(&m.name) == key
            });
            let judged = matches!(
                b.pin(pin).etype.get(),
                Some(EcadPinType::Input | EcadPinType::PowerIn)
            );
            if similar.is_some() || judged {
                out.push(finding(
                    cx,
                    &[(net, pin)],
                    similar.map(|(_, m)| m.name.as_str()),
                ));
            } else {
                spare.entry(b.pin(pin).part).or_default().push((net, pin));
            }
        }
        out.extend(spare.values().map(|nets| finding(cx, nets, None)));
        out
    }
}

/// The finding on one-pin nets of one part, with a net whose name is nearly the same
fn finding(cx: &Ctx, nets: &[(NetId, PinId)], similar: Option<&str>) -> Finding {
    let b = cx.board();
    let message = if let [(net, pin)] = nets {
        format!(
            "{} reaches one pin only ({}): a label without a partner, or a misspelled one",
            b.net(*net).name,
            b.pin_name(*pin)
        )
    } else {
        let listed: Vec<String> = nets
            .iter()
            .map(|(net, pin)| format!("{} ({})", b.net(*net).name, b.pin_name(*pin)))
            .collect();
        format!(
            "{} nets reach one pin only: {}: labels without a partner, or misspelled ones",
            nets.len(),
            listed.join(", ")
        )
    };
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().map(|(net, _)| *net))
        .pins(nets.iter().map(|(_, pin)| *pin))
        .message(message)
        .fix("rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)");
    if let Some(name) = similar {
        f = f.fact(
            "similar net (WIRE-2)",
            name,
            Provenance::Derived {
                rule: "the names equal once case, separators and markers are normalised".into(),
            },
        );
    }
    f.build()
}

inventory::submit!(Registered(&Wire1));

#[cfg(test)]
mod tests {
    #[test]
    fn one_pin_nets() {
        assert_eq!(
            crate::testing::fingerprints(&super::Wire1, "wire-1_single_pin_nets"),
            [
                "WIRE-1:net /UART2_TX|pin U1.1",
                "WIRE-1:net /UART_2_TX|pin J1.1",
            ]
        );
    }

    /// An unlabelled bus between two sheets stays apart from a labelled bus of the same name on the parent sheet
    #[test]
    fn unlabelled_bus_apart() {
        assert_eq!(
            crate::testing::fingerprints(&super::Wire1, "wire-1_unlabelled_bus_apart"),
            [
                "WIRE-1:net /Controller/SIG_CS|pin R2.1",
                "WIRE-1:net /SIG_CS|pin R5.1",
            ]
        );
    }

    #[test]
    fn spare_pins_of_one_part_are_one_finding() {
        let sheet =
            include_str!("../../../test_schematics/sources/wire-1_single_pin_nets.kicad_sch");
        // The two nets of the connector get names of their own, so the MCU's output and input end there
        let sheet = sheet.replace("\"UART_2_TX\"", "\"DBG_A\"").replacen(
            "(label \"UART2_RX\" (at 60.96",
            "(label \"DBG_B\" (at 60.96",
            1,
        );
        assert_eq!(
            crate::testing::fingerprints_of(&super::Wire1, &sheet),
            [
                "WIRE-1:net /DBG_A|net /DBG_B|pin J1.1|pin J1.2",
                "WIRE-1:net /UART2_RX|pin U1.2",
                "WIRE-1:net /UART2_TX|pin U1.1",
            ]
        );
    }
}
