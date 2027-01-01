//! `DEC-5` Datasheet filter or bypass capacitor missing or off value

use super::dec_5_internal;
use crate::meta::*;
use crate::required::{Accepted, Found, Owner, cases, find, least, supplied};
use crate::{Ctx, Finding};
use erc_model::part_data::RequiredTo;

pub struct Dec5;

static META: CheckMeta = CheckMeta {
    id: "DEC-5",
    category: "DEC",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["GND-5"],
    params: &[Param {
        name: "value_share_min",
        default: 0.5,
        unit: "",
        doc: "the smallest capacitance accepted, as a share of the datasheet's typical value",
        choices: &[],
    }],
};

impl Check for Dec5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pin the part data asks a capacitor at that no other check owns ([`Owner`]): none there, too little for
    /// the typical value or the minimum, or more than the maximum. A pin supplied from outside is part of that rail:
    /// it needs only the minimum, and a rail without any capacitor is `DEC-1`'s. A capacitor to the ground of the
    /// other isolated side does not count. The pins of internal supplies that are open, on a connector or loaded
    /// with another chip follow as candidates.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let share = cx.param(&META, "value_share_min");
        let mut out: Vec<Finding> = cases(cx, Owner::Filter)
            .iter()
            .filter_map(|case| {
                let outside = supplied(cx, case);
                let found = find(cx, case);
                // A charge pump that is not used has its capacitor pin tied to the other end
                let unused = matches!(case.required.to, RequiredTo::Pin(_))
                    && matches!(found, Found::Tied(_));
                if unused || outside && matches!(found, Found::Missing { .. }) {
                    return None;
                }
                let figure = case.required.value.as_ref();
                let accepted = figure.map_or_else(Accepted::default, |f| Accepted {
                    min: least(f, share, outside),
                    max: f.max,
                });
                case.judge(
                    cx,
                    &META,
                    &found,
                    accepted,
                    "the capacitor the datasheet gives for this pin, next to it",
                )
            })
            .collect();
        out.extend(dec_5_internal::judge(cx, &META));
        out
    }
}

inventory::submit!(Registered(&Dec5));

#[cfg(test)]
mod tests {
    #[test]
    fn filter_capacitors() {
        // U2 has none at CAP, U3 10 nF, U6 100 nF at VDDCR, U8's charge pump capacitor goes to ground instead of BAT,
        // U10 100 µF at VOUT, and U11's capacitor C13 goes to GND, the other side of the isolator U13. Right: U12 with
        // C14 on GND_ISO, U1, U4 (CAP tied to a 1.8 V DVDD), U5, U7 and U9
        let found = crate::testing::fingerprints(&super::Dec5, "dec-5_filter_capacitors");
        assert_eq!(
            found,
            [
                "DEC-5:part C12|pin U10.6",
                "DEC-5:part C13|pin U11.18",
                "DEC-5:part C2|pin U3.18",
                "DEC-5:part C6|pin U6.6",
                "DEC-5:part C9|pin U8.46",
                "DEC-5:pin U2.18",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn internal_supplies() {
        // Candidates: U1's pin is open, U2's goes to the connector J2, U3's supplies U4. Right: U5 with its capacitor
        // alone and a test point, U6 whose regulator is bypassed from +1V8
        let report = crate::testing::report_with(
            &super::Dec5,
            "dec-5_internal_supply",
            &crate::testing::with_project("dec-5_internal_supply"),
        );
        let found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        assert_eq!(
            found,
            [
                "DEC-5:net /VCORE_2|pin U2.3",
                "DEC-5:net /VCORE_3|pin U3.3",
                "DEC-5:pin U1.3",
            ],
            "{found:?}"
        );
        assert!(report.findings.iter().all(|f| f.confidence == crate::Confidence::Candidate));
    }
}
