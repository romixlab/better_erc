//! `DBG-27` JTAG enable pin at the wrong level

use super::debug_pins::{DebugLine, DebugPort, floats_inside};
use super::pin_reach;
use crate::boot::boot_pins::level;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_model::part_data::StrapLevel;
use erc_model::{PartId, PinId, Provenance};

pub struct Dbg27;

static META: CheckMeta = CheckMeta {
    id: "DBG-27",
    category: "DBG",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins that the part data gives a `jtag_level` for, at parts whose debug clock and data reach a connector or a
    /// test point: one straight on a supply or ground of the other level, and an open one that nothing inside holds at
    /// its level. A resistor to the other level can be taken off or overridden, so it counts as chosen. Where the level
    /// counts only with a setting of the design inside the part (`jtag_level_if`), it is a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) || !has_probe_access(cx, *part) {
                continue;
            }
            for data in &entry.data.pins {
                let Some(wanted) = data.jtag_level else {
                    continue;
                };
                for pin in named_pins(cx.view(), *part, &data.names) {
                    let Some(how) = wrong(cx, pin, wanted) else {
                        continue;
                    };
                    let source = Provenance::PartDb {
                        file: entry.file.clone(),
                        entry: entry.entry.clone(),
                    };
                    let mut finding = cx.finding(&META);
                    let mut condition = String::new();
                    if let Some(setting) = &data.jtag_level_if {
                        finding = finding.severity(Severity::Suggestion).candidate();
                        condition = format!(" if {setting}");
                    }
                    out.push(
                        finding
                            .pin(pin)
                            .related_nets(cx.board().pin(pin).net)
                            .message(format!(
                                "{} {how}, which can turn the debug port off that is wired to a connector or test points: the port needs the pin {}{condition}",
                                pin_list(cx, &[pin]),
                                wanted.name(),
                            ))
                            .fact(
                                "level for the debug port",
                                format!("{} ({})", wanted.name(), data.doc),
                                source,
                            )
                            .fix(format!(
                                "a resistor that holds the pin {}, and a test point where the other level has a use too",
                                wanted.name()
                            ))
                            .build(),
                    );
                }
            }
        }
        out
    }
}

/// Whether the clock and the data line of the part's debug port each reach a connector or a test point
fn has_probe_access(cx: &Ctx, part: PartId) -> bool {
    DebugPort::of(cx, part).is_some_and(|port| {
        [DebugLine::Clock, DebugLine::Data].iter().all(|line| {
            port.of_line(*line)
                .any(|pin| !pin_reach(cx, pin).is_empty())
        })
    })
}

/// How a pin misses its level: tied straight to the other one, or open with no pull inside to its own
fn wrong(cx: &Ctx, pin: PinId, wanted: StrapLevel) -> Option<&'static str> {
    let power = cx.power();
    let net = cx.board().pin(pin).net;
    if let Some(net) = net.filter(|net| power.is_power_net(*net)) {
        return match wanted {
            StrapLevel::High => power.is_ground(net).then_some("is tied to ground"),
            StrapLevel::Low => power.is_rail(net).then_some("is tied to a supply"),
        };
    }
    let held = net.map(|net| level(cx, net)).unwrap_or_default();
    if !held.up.is_empty() || !held.down.is_empty() || held.may_be_held(cx, pin) {
        return None;
    }
    let inside = cx
        .pins()
        .get(pin)
        .and_then(|model| model.pull.as_ref())
        .map(|pull| StrapLevel::from(pull.value.side));
    match inside {
        Some(inside) => {
            (inside != wanted).then_some("is open and pulled to the other level inside")
        }
        None => floats_inside(cx, pin).map(|_| "is open and floats"),
    }
}

inventory::submit!(Registered(&Dbg27));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    #[test]
    fn jtag_enable_pins() {
        // JTAGEN of U1 on ground, JTAGSEL of U4 on 3.3 V. Right: JTAGEN of U2 open, with its pull-up inside, and at U3
        // pulled down by 1 kΩ. U5 is not in the part data
        let found = fingerprints(&super::Dbg27, "dbg-27_jtag_enable_level");
        assert_eq!(found, ["DBG-27:pin U1.7", "DBG-27:pin U4.5"], "{found:?}");
        // The level of JTAGEN counts only with JTAG pin sharing on in the design, which the drawing does not show
        let schematic = "dbg-27_jtag_enable_level";
        let report = report_with(&super::Dbg27, schematic, &with_project(schematic));
        let [candidate] = &report.candidates[..] else {
            panic!("{:?}", report.candidates);
        };
        assert_eq!(candidate.fingerprint_names(), "DBG-27:pin U1.7");
        assert!(
            candidate
                .message
                .ends_with("high if JTAG pin sharing is on in the design"),
            "{}",
            candidate.message
        );
    }

    #[test]
    fn open_enable_pin_without_a_pull() {
        let mut opts = with_project("dbg-27_jtag_enable_level");
        let data = "[docs]\nX = \"Example\"\n[[part]]\nname = \"EX400\"\nmatch = [\"EX400*\"]\n\
                    [[part.pin]]\nnames = [\"SCAN_EN\"]\njtag_level = \"high\"\nreset = \"high_z\"\n\
                    doc = \"X p. 1\"\n";
        opts.config
            .part_files
            .insert("ex400.toml".to_owned(), data.to_owned());
        let found = fingerprints_with(&super::Dbg27, "dbg-27_jtag_enable_level", &opts);
        assert_eq!(
            found,
            ["DBG-27:pin U1.7", "DBG-27:pin U4.5", "DBG-27:pin U5.7"],
            "{found:?}"
        );
    }
}
