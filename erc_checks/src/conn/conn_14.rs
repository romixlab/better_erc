//! `CONN-14` FPC or FFC contact side does not give the pin order

use super::mated::{Boards, describe, mating};
use crate::link::cable::{CableKind, Order, SideSource, side_name};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::LinkMap;
use erc_model::layout::Side;

pub struct Conn14;

static META: CheckMeta = CheckMeta {
    id: "CONN-14",
    category: "CONN",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::System,
    needs: &[Need::Graph, Need::Rails, Need::MultiBoard],
    overlaps: &[],
    params: &[],
};

impl Check for Conn14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each link over a flat cable (`[parts.REF] cable`): the pin order the cable type, the connectors' contact
    /// sides and the sides of their boards they sit on give, and the mated pins in that order whose roles clash
    /// (as CONN-13 reads them); the other order named when it has no clash
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let boards = Boards::new(cx);
        let mut out = Vec::new();
        for link in &cx.design.links {
            let host = cx.board().part(link.a.1);
            let Some(cable) = cx
                .config()
                .parts
                .get(&host.designator)
                .and_then(|s| s.cable.as_ref())
            else {
                continue;
            };
            let m = mating(&boards, link, 0);
            if m.clashes.is_empty() {
                continue;
            }
            let order = cable.order(cx.board(), link.a.1, cx.design.board(link.b.0), link.b.1);
            let (a, b) = (boards.end(link.a), boards.end(link.b));
            let other = mating(
                &boards,
                &erc_model::BoardLink {
                    map: if order.reversed {
                        LinkMap::ByNumber
                    } else {
                        LinkMap::Reversed
                    },
                    ..link.clone()
                },
                0,
            );
            let last = cx
                .board()
                .part(link.a.1)
                .pins
                .iter()
                .filter_map(|p| cx.board().pin(*p).number.parse::<u32>().ok())
                .max()
                .unwrap_or(1);
            let mut message = format!(
                "{a} to {b} over a {} cable, {}: pin 1 meets pin {}: {}",
                cable.kind.name(),
                facts(&order, cable.contacts, [&a, &b]),
                if order.reversed { last } else { 1 },
                describe(&boards, link, &m.clashes)
            );
            if other.clashes.is_empty() && other.agreeing > 0 {
                message.push_str("; in the other order no pins clash");
            }
            let finding = cx
                .finding(&META)
                .part(link.a.1)
                .message(message)
                .fix(format!(
                    "each of these turns the pin order: {}, the other contact side on one connector, one connector on the other side of its board; write the cable into both schematics and the BOM",
                    match cable.other_kind() {
                        CableKind::SameSide => "a same-side cable",
                        CableKind::OppositeSide => "an opposite-side cable",
                    }
                ))
                .build();
            out.push(boards.relate_far(finding, link));
        }
        out
    }
}

/// The contact and board sides of both connectors as a message lists them: `both top-contact on the top (assumed: no
/// layout, no cable.sides)`, `J4 top-contact on the top, camera/J1 bottom-contact on the bottom (layout)`
fn facts(order: &Order, contacts: [Side; 2], names: [&str; 2]) -> String {
    let source = |s: SideSource| match s {
        SideSource::ProjectFile => "",
        SideSource::Layout => " (layout)",
        SideSource::Assumed => " (assumed: no layout, no cable.sides)",
    };
    let one = |i: usize| {
        format!(
            "{}-contact on the {}",
            side_name(contacts[i]),
            side_name(order.sides[i].0)
        )
    };
    if one(0) == one(1) && order.sides[0].1 == order.sides[1].1 {
        format!("both {}{}", one(0), source(order.sides[0].1))
    } else {
        (0..2)
            .map(|i| format!("{} {}{}", names[i], one(i), source(order.sides[i].1)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

inventory::submit!(Registered(&Conn14));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn same_side_cable_reverses() {
        let case = "conn-14_ffc_same_side";
        let found = fingerprints(&super::Conn14, case);
        assert_eq!(found, ["CONN-14:part J1"], "{found:?}");
        let report = report_with(&super::Conn14, case, &with_project(case));
        assert_eq!(
            report.findings[0].message,
            "J1 to camera/J1 over a same-side cable, both top-contact on the top (assumed: no layout, no cable.sides): pin 1 meets pin 6: pin 1 +3V3 meets camera/CLK on pin 6, pin 6 /CLK meets camera/+3V3 on pin 1; in the other order no pins clash"
        );
    }

    #[test]
    fn links_without_a_cable_are_left_to_conn_13() {
        let found = fingerprints(&super::Conn14, "conn-13_mirrored_mezzanine");
        assert!(found.is_empty(), "{found:?}");
    }
}
