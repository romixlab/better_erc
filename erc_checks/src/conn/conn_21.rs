//! `CONN-21` Mating pair joins two different signals

use super::mated::{Boards, better, describe, mating};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Conn21;

static META: CheckMeta = CheckMeta {
    id: "CONN-21",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::System,
    needs: &[Need::Graph, Need::Rails, Need::MultiBoard],
    overlaps: &[],
    params: &[],
};

impl Check for Conn21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each link between boards, over a cable too, in every orientation it mates in: the mated pins whose nets are
    /// named after different signals of one interface (SDA on SCL), and a named signal on ground where the other
    /// connector has that signal on another pin. An orientation whose supplies clash is CONN-13's or CONN-14's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let boards = Boards::new(cx);
        let mut out = Vec::new();
        for link in &cx.design.links {
            let mut what = Vec::new();
            for o in 0..link.orientations() {
                let m = mating(&boards, link, o);
                if !m.clashes.is_empty() || m.crossed.is_empty() {
                    continue;
                }
                let list = describe(&boards, link, &m.crossed);
                what.push(match link.orientation_name(o) {
                    Some(name) => format!("{name}: {list}"),
                    None => list,
                });
            }
            if what.is_empty() {
                continue;
            }
            let (a, b) = (boards.end(link.a), boards.end(link.b));
            let mut message = format!("{a} mates {b}: {}", what.join("; "));
            let host = &cx.board().part(link.a.1).designator;
            let settings = cx.config().parts.get(host);
            // A cable's type and sides give its pin order, not a map
            let is_cable = settings.is_some_and(|s| s.cable.is_some());
            let alt = (link.orientations() == 1 && !is_cable)
                .then(|| better(&boards, link))
                .flatten();
            if let Some(alt) = &alt {
                message.push_str(&format!("; with {} the signals meet their own", alt.name));
            }
            let one_table = "give each signal the same pin on both connectors, from one signal table for the interface";
            let fix = match alt.and_then(|a| a.setting) {
                Some(setting) => format!(
                    "if the boards really meet that way, set {setting} under [parts.{host}]; else {one_table}"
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

inventory::submit!(Registered(&Conn21));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn swapped_i2c_and_an_interrupt_on_ground() {
        let case = "conn-21_swapped_signals";
        let report = report_with(&super::Conn21, case, &with_project(case));
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        // J2 joins the same signals by their own pins, and its /DETECT meets ground
        assert_eq!(
            messages,
            [
                "J1 mates mezz/P1: pin 3 /SDA meets mezz/SCL on pin 3, pin 4 /SCL meets mezz/SDA on pin 4, \
                 pin 5 GND meets mezz/INT on pin 5, pin 6 /INT meets mezz/GND on pin 6"
            ]
        );
    }

    #[test]
    fn quiet_where_supplies_clash_and_on_straight_links() {
        for case in [
            "conn-13_mirrored_mezzanine",
            "conn-13_usb_c_flipped",
            "conn-14_ffc_same_side",
            "i2c-1_pull_ups_on_linked_board",
            "short-5_fixture_short",
        ] {
            let found = fingerprints(&super::Conn21, case);
            assert!(found.is_empty(), "{case}: {found:?}");
        }
    }
}
