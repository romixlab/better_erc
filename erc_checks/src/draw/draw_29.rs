//! `DRAW-29` Pin joined directly to another pin, with no wire between them

use super::near::{Index, TiedPin};
use super::{PIN_LEAD, at, location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::PinRef;
use erc_model::Pt;
use erc_model::geometry::DrawnPin;
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw29;

static META: CheckMeta = CheckMeta {
    id: "DRAW-29",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[PIN_LEAD],
};

/// The parts' pins that end at one of the points, in the sheet's order, power symbols left out: a power symbol sits
/// on a pin by design
fn part_pins<'s>(scene: &Index<'s, '_>, at: [Pt; 2]) -> BTreeMap<PinRef, &'s DrawnPin> {
    let symbols = &scene.scene().geometry.symbols;
    let ending = at.into_iter().flat_map(|p| scene.pins_at(p));
    let of_part = ending.filter(|p| !symbols[p.pin.symbol].power);
    of_part
        .map(|TiedPin { pin, .. }| (pin, &symbols[pin.symbol].pins[pin.pin]))
        .collect()
}

impl Check for Draw29 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two pins of different symbols on one point, or facing each other over less wire than the lead
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let lead = nm(cx, &META, &PIN_LEAD);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            let scene = &Index::new(scene);
            let symbols = &scene.geometry.symbols;
            let mut seen: BTreeSet<(PinRef, PinRef)> = BTreeSet::new();
            for (ra, a) in scene.pins().filter(|(r, _)| !symbols[r.symbol].power) {
                let end: Pt = scene.run_end(a.at, a.outward);
                for (rb, b) in part_pins(scene, [a.at, end]) {
                    let gap = (end.x - a.at.x).abs() + (end.y - a.at.y).abs();
                    let touching = a.at == b.at;
                    let short = gap > 0 && gap < lead && end == b.at;
                    if ra.symbol == rb.symbol || !(touching || short) {
                        continue;
                    }
                    if !seen.insert((ra.min(rb), ra.max(rb))) {
                        continue;
                    }
                    let (Some(ia), Some(ib)) = (scene.pin_item(ra), scene.pin_item(rb)) else {
                        continue;
                    };
                    let how = if touching {
                        "sits on"
                    } else {
                        "is too close to"
                    };
                    out.push(
                        cx.finding(&META)
                            .subject(sheet)
                            .scene_item(sheet, ia)
                            .scene_item(sheet, ib)
                            .location(location(scene, ia, a.at))
                            .location(location(scene, ib, b.at))
                            .message(format!("{} {how} {}", at(cx, ia, a.at), at(cx, ib, b.at)))
                            .fix("move the parts apart: at least the pin lead (`drawing.pin_lead`) of wire between two pins")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw29));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw29, "draw-29_pin_on_pin"),
            [
                "DRAW-29:item R1.2 pin|item R2.1 pin|sheet /",
                "DRAW-29:item R3.2 pin|item R4.1 pin|sheet /"
            ]
        );
    }
}
