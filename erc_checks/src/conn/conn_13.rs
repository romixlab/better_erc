//! `CONN-13` Mating pair pinout not mirrored

use super::mated::{Boards, better, describe, mating};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Conn13;

static META: CheckMeta = CheckMeta {
    id: "CONN-13",
    category: "CONN",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::System,
    needs: &[Need::Graph, Need::Rails, Need::MultiBoard],
    overlaps: &[],
    params: &[],
};

impl Check for Conn13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each link between boards, but a flat cable's (CONN-14), in every orientation it mates in: the mated pins
    /// whose roles clash, each read on its own board (a supply on ground, supplies of two voltages, a supply on a
    /// signal), and a link whose two connectors have no pin number in common
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let boards = Boards::new(cx);
        let mut out = Vec::new();
        for link in &cx.design.links {
            let host = cx.board().part(link.a.1);
            if cx
                .config()
                .parts
                .get(&host.designator)
                .is_some_and(|s| s.cable.is_some())
            {
                continue;
            }
            let (a, b) = (boards.end(link.a), boards.end(link.b));
            let mut what = Vec::new();
            for o in 0..link.orientations() {
                let m = mating(&boards, link, o);
                if m.pairs == 0 {
                    what.push(format!(
                        "no pin of {a} pairs with a pin of {b}: their pin numbers differ"
                    ));
                    break;
                }
                if m.clashes.is_empty() {
                    continue;
                }
                let list = describe(&boards, link, &m.clashes);
                what.push(match link.orientation_name(o) {
                    Some(name) => format!("{name}: {list}"),
                    None => list,
                });
            }
            if what.is_empty() {
                continue;
            }
            let mut message = format!("{a} mates {b}: {}", what.join("; "));
            let one_table = "define the pinout once, as a signal table for the interface, and draw both connectors from it, each as it faces the other";
            let alt = (link.orientations() == 1)
                .then(|| better(&boards, link))
                .flatten();
            if let Some(alt) = &alt {
                message.push_str(&format!("; with {} no pins clash", alt.name));
            }
            let fix = match alt.and_then(|a| a.setting) {
                Some(setting) => format!(
                    "if the boards really meet that way, set {setting} under [parts.{}]; else {one_table}",
                    host.designator
                ),
                None => one_table.to_owned(),
            };
            let finding = cx
                .finding(&META)
                .part(link.a.1)
                .message(message)
                .fix(fix)
                .build();
            out.push(boards.relate_far(finding, link));
        }
        out
    }
}

inventory::submit!(Registered(&Conn13));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn mirrored_mezzanine_and_unkeyed_header() {
        let case = "conn-13_mirrored_mezzanine";
        let found = fingerprints(&super::Conn13, case);
        assert_eq!(found, ["CONN-13:part J1", "CONN-13:part J2"], "{found:?}");
        let report = report_with(&super::Conn13, case, &with_project(case));
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert!(
            messages[0].contains("pin 1 +3V3 meets mezz/GND on pin 1")
                && messages[0].ends_with("with the rows swapped (pin 1 on pin 2) no pins clash"),
            "{messages:?}"
        );
        assert!(
            messages[1]
                .starts_with("J2 mates fan/P1: turned round: pin 1 +5V meets fan/GND on pin 3"),
            "{messages:?}"
        );
    }

    #[test]
    fn usb_c_plug_flipped() {
        let case = "conn-13_usb_c_flipped";
        let report = report_with(&super::Conn13, case, &with_project(case));
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(
            messages,
            ["J1 mates adapter/P1: plug flipped: pin B4 GND meets adapter/VBUS on pin A4"]
        );
    }

    /// The host has a J1 of its own: the message and the related subject name the linked board's by its board
    #[test]
    fn the_linked_connector_is_named_by_its_board() {
        let case = "rail-3_linked_boards_at_odds";
        let report = report_with(&super::Conn13, case, &with_project(case));
        let [finding] = &report.findings[..] else {
            panic!("{:?}", report.findings);
        };
        assert!(
            finding.message.starts_with("J2 mates pump/J1: "),
            "{}",
            finding.message
        );
        assert_eq!(finding.fingerprint, "CONN-13:part J2");
        let related: Vec<String> = finding.related.iter().map(|s| s.to_string()).collect();
        assert_eq!(related, ["part pump/J1"]);
    }

    #[test]
    fn a_cable_is_left_to_conn_14() {
        let found = fingerprints(&super::Conn13, "conn-14_ffc_same_side");
        assert!(found.is_empty(), "{found:?}");
    }
}
