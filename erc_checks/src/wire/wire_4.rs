//! `WIRE-4` Sheet pin without a label inside, or unconnected outside

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::drawing::Drawing;
use erc_analysis::graph::net_pins;
use erc_model::{EcadPinType, LabelId, LabelKind, Subject};
use std::collections::BTreeSet;

pub struct Wire4;

static META: CheckMeta = CheckMeta {
    id: "WIRE-4",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Drawing, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// Whether a sheet pin that is open on the parent carries a spare I/O of an IC: the label inside names a net with
/// that one pin, a pin that may stay open. WIRE-1 reports the net, as a warning.
fn spare_io(cx: &Ctx, pin: LabelId) -> bool {
    use EcadPinType::{Bidirectional, OpenCollector, OpenEmitter, Output, TriState};
    let b = cx.board();
    let pin = b.label(pin);
    if cx.config().disabled.contains("WIRE-1") {
        return false;
    }
    let inside = Drawing::of_kind(b, LabelKind::Hierarchical)
        .map(|l| b.label(l))
        .find(|l| Some(l.sheet) == pin.child && l.text == pin.text);
    let Some(net) = inside.and_then(|l| l.net) else {
        return false;
    };
    let pins: Vec<_> = net_pins(b, net).collect();
    let [only] = pins[..] else { return false };
    let may_stay_open = matches!(
        b.pin(only).etype.get(),
        Some(Bidirectional | OpenCollector | OpenEmitter | Output | TriState)
    );
    may_stay_open && cx.classes().get(b.pin(only).part).is_ic()
}

impl Check for Wire4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet symbol, by exact name: its pins with no hierarchical label inside or nothing attached on the
    /// parent, and the hierarchical labels inside it has no pin for. A symbol in a parent that is itself used
    /// several times is reported once. A pin that only carries a spare I/O of an IC out of its sheet is WIRE-1's
    /// ([`spare_io`]). A root sheet has no symbol, and the labels of a sheet file that was not read
    /// are not known.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let d = cx.drawing();
        // The parent's file, the sheet's name in it, the pin or label name
        let mut seen: BTreeSet<(&str, Option<&str>, &str)> = BTreeSet::new();
        let mut out = Vec::new();
        for id in Drawing::of_kind(b, LabelKind::SheetPin) {
            let pin = b.label(id);
            let no_label = pin.child.is_some() && d.unmatched_sheet_pins.contains(&id);
            let problem = match (no_label, pin.dangling) {
                (true, true) => {
                    "has no hierarchical label of that name inside, and nothing is attached to it on the parent sheet"
                }
                (true, false) => "has no hierarchical label of that name inside",
                (false, true) if spare_io(cx, id) => continue,
                (false, true) => "has nothing attached to it on the parent sheet",
                (false, false) => continue,
            };
            let name = pin.child.map(|c| b.sheet(c).name.as_str());
            if !seen.insert((b.sheet(pin.sheet).file.as_str(), name, pin.text.as_str())) {
                continue;
            }
            let sheet = pin.child.unwrap_or(pin.sheet);
            let of = match pin.child {
                Some(c) => format!("sheet {}", b.sheet_path(c)),
                None => format!("a sheet in {}", b.sheet_path(pin.sheet)),
            };
            out.push(
                cx.finding(&META)
                    .subject(Subject::Sheet(cx.board_id, sheet))
                    .subject(Subject::Label(cx.board_id, id))
                    .message(format!("pin `{}` of {of} {problem}", pin.text))
                    .fix(if no_label {
                        "give the label inside and the sheet pin one name (KiCad: Sync Sheet Pins), or delete the stale pin"
                    } else {
                        "wire the sheet pin, or put a no-connect flag on it when the port is left open on purpose"
                    })
                    .build(),
            );
        }
        for id in &d.unmatched_hierarchical {
            let label = b.label(*id);
            let sheet = b.sheet(label.sheet);
            let Some(parent) = sheet.parent else { continue };
            let key = (
                b.sheet(parent).file.as_str(),
                Some(sheet.name.as_str()),
                label.text.as_str(),
            );
            if !seen.insert(key) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(Subject::Sheet(cx.board_id, label.sheet))
                    .subject(Subject::Label(cx.board_id, *id))
                    .message(format!(
                        "hierarchical label `{}` in sheet {} has no pin of that name on the sheet symbol",
                        label.text,
                        b.sheet_path(label.sheet)
                    ))
                    .fix("import the sheet pin and wire it (KiCad: Sync Sheet Pins), or delete the label")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Wire4));

#[cfg(test)]
mod tests {
    #[test]
    fn sheet_pins() {
        // One driver sheet used twice: MOTOR_L still has the old name FAULT, MOTOR_R's EN is not wired. Its DIAG has
        // a no-connect flag on the parent and stays quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Wire4, "wire-4_sheet_pins"),
            [
                "WIRE-4:label EN|sheet /MOTOR_R/",
                "WIRE-4:label FAULT|sheet /MOTOR_L/",
                "WIRE-4:label nFAULT|sheet /MOTOR_L/",
            ]
        );
    }

    /// The motor drivers with ICs in place of the resistors, whose pins are of this type
    fn drivers(pin_type: &str) -> Vec<String> {
        let read = |name: &str| {
            let dir = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../test_schematics/sources/wire-4_sheet_pins"
            );
            std::fs::read_to_string(format!("{dir}/{name}")).unwrap()
        };
        let child = "wire-4_sheet_pins_driver.kicad_sch";
        let inside = read(child)
            .replace("Device:R", "Fixture:Driver")
            .replace("\"R_", "\"Driver_")
            .replace("\"R", "\"U")
            .replace("\"Ueference\"", "\"Reference\"")
            .replace("(pin passive", &format!("(pin {pin_type}"));
        let files = erc_model::MemFiles::default()
            .with(
                "wire-4_sheet_pins.kicad_sch",
                read("wire-4_sheet_pins.kicad_sch"),
            )
            .with(child, inside);
        let design =
            erc_kicad::project::read(&files, "wire-4_sheet_pins.kicad_sch", &Default::default())
                .unwrap()
                .design;
        let report = crate::run_with(&[&super::Wire4], &design, &Default::default()).unwrap();
        let mut found: Vec<String> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names().to_owned())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn a_spare_io_may_stay_in_its_sheet() {
        let stale = [
            "WIRE-4:label FAULT|sheet /MOTOR_L/",
            "WIRE-4:label nFAULT|sheet /MOTOR_L/",
        ];
        assert_eq!(drivers("bidirectional"), stale);
        let open = "WIRE-4:label EN|sheet /MOTOR_R/";
        assert_eq!(drivers("input"), [open, stale[0], stale[1]]);
    }
}
