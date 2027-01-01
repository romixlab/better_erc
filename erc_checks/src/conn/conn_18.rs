//! `CONN-18` Power and ground on adjacent pins

use super::conn_18_rows::{Rows, is_unshrouded, own_pinout};
use super::{connectors, contacts};
use crate::meta::*;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::power::RailKind;
use erc_model::NetId;

pub struct Conn18;

static META: CheckMeta = CheckMeta {
    id: "CONN-18",
    category: "CONN",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[Param {
        name: "keyed",
        default: 0.0,
        unit: "",
        doc: "whether shrouded and keyed connectors, and those with only supply and ground, need an open contact between the two as well (yes), as ECSS asks for spacecraft",
        choices: &["no", "yes"],
    }],
};

impl Check for Conn18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted pin headers and sockets with a pinout of the designer's own and at least one pin that is neither
    /// supply nor ground, so another order exists: a rail (no reference) next to a ground.
    /// With `keyed` on, every connector with a pinout of the designer's own.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let supply = |net: NetId| {
            power
                .rails
                .get(&net)
                .is_some_and(|r| r.kind != RailKind::Reference)
        };
        let keyed = cx.choice(&META, "keyed") == "yes";
        let mut out = Vec::new();
        for part in connectors(cx) {
            let unshrouded = is_unshrouded(cx, part);
            if !(unshrouded || keyed) || !own_pinout(cx, part) {
                continue;
            }
            let Some(rows) = Rows::of(cx, part) else {
                continue;
            };
            let separable = b
                .part(part)
                .pins
                .iter()
                .filter(|p| !is_shell_pin(b.pin(**p)))
                .any(|p| connected(cx, *p).is_none_or(|n| !power.is_power_net(n)));
            if !separable && !keyed {
                continue;
            }
            let shorts: Vec<_> = rows
                .neighbours(cx, &contacts(cx, part))
                .into_iter()
                .filter_map(|(x, y)| {
                    if supply(x.1) && power.is_ground(y.1) {
                        Some((x, y))
                    } else if supply(y.1) && power.is_ground(x.1) {
                        Some((y, x))
                    } else {
                        None
                    }
                })
                .collect();
            if shorts.is_empty() {
                continue;
            }
            let list: Vec<String> = shorts
                .iter()
                .map(|(rail, ground)| {
                    format!(
                        "{} on pin {} next to {} on pin {}",
                        b.net(rail.1).name,
                        b.pin(rail.0).number,
                        b.net(ground.1).name,
                        b.pin(ground.0).number
                    )
                })
                .collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .related_pins(shorts.iter().flat_map(|(x, y)| [x.0, y.0]))
                    .related_nets(shorts.iter().flat_map(|(x, y)| [x.1, y.1]))
                    .message(format!(
                        "{} {} has {}: {} shorts the supply",
                        if unshrouded { "header" } else { "connector" },
                        b.part(part).designator,
                        list.join(", "),
                        if unshrouded {
                            "a plug tilted or one pin off, or a probe that slips,"
                        } else {
                            "a loose strand or a bent contact"
                        }
                    ))
                    .fix(if keyed {
                        "a signal or a spare pin between supply and ground"
                    } else {
                        "a signal or a spare pin between supply and ground, or a shrouded, keyed connector"
                    })
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Conn18));

#[cfg(test)]
mod tests {
    #[test]
    fn supply_next_to_ground() {
        // J9 and J10 are the standard 20-pin JTAG connector, whose pinout has the 5 V supply next to a ground; the
        // VTref of J10 is on no rail. J12 is J8, the 10-pin debug connector, with 5 V on its key pin
        let found = crate::testing::fingerprints(&super::Conn18, "conn-18_supply_next_to_ground");
        assert_eq!(
            found,
            ["CONN-18:part J1", "CONN-18:part J12", "CONN-18:part J4"],
            "{found:?}"
        );
    }

    #[test]
    fn keyed_connectors_by_setting() {
        // J1 and J3 have +24V beside ground. Right: J2 with an open contact between them
        let sheet = "conn-18_keyed_power";
        let found = crate::testing::fingerprints(&super::Conn18, sheet);
        assert_eq!(found, ["CONN-18:part J1", "CONN-18:part J3"], "{found:?}");
        let without =
            crate::testing::fingerprints_with(&super::Conn18, sheet, &crate::RunOptions::default());
        assert!(without.is_empty(), "{without:?}");
        // They are keyed already, so the fix asks for no keyed connector
        let report = crate::testing::report_with(
            &super::Conn18,
            sheet,
            &crate::testing::with_project(sheet),
        );
        let fixes: Vec<&str> = report
            .findings
            .iter()
            .filter_map(|f| f.fix.as_deref())
            .collect();
        assert_eq!(
            fixes,
            ["a signal or a spare pin between supply and ground"; 2]
        );
    }
}
