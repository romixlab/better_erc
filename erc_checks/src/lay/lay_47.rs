//! `LAY-47` Part opposite a BGA

use super::lay_38::{body, with_body};
use super::side_name;
use crate::meta::*;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::region::Region;
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pad, Pt};
use erc_model::{PartClass, PartId, Provenance};

pub struct Lay47;

static META: CheckMeta = CheckMeta {
    id: "LAY-47",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
    ],
    overlaps: &[],
    params: &[],
};

/// The fewest round pads in a grid that are the balls of a package
const BALLS_MIN: usize = 4;

/// What a body and a field of balls may share and still only touch, nm
const TOUCH_NM: f64 = 50_000.0;

/// The most parts a message names
const NAMED_MAX: usize = 6;

/// Whether a pad has the number of a place in a grid: a row of one or two letters, then a column (`A1`, `AB12`)
fn is_grid_number(number: &str) -> bool {
    let column = number.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let row = number.len() - column.len();
    (1..=2).contains(&row) && !column.is_empty() && column.chars().all(|c| c.is_ascii_digit())
}

/// Whether the name of a footprint says ball grid or wafer-level package. A lead frame package may be called chip scale
/// too (`LFCSP`), and is none.
fn says_balls(lib_id: &str) -> bool {
    let name = lib_id.rsplit(':').next().unwrap_or(lib_id).to_uppercase();
    ["BGA", "WLCSP", "WLP"].iter().any(|w| name.contains(w))
}

/// The surface-mount pads of a part on its own side
fn lands<'l>(layout: &'l Layout, f: &'l Footprint) -> impl Iterator<Item = &'l Pad> {
    let side = f.side;
    layout
        .pads_of(f)
        .filter(move |p| p.kind == "smd" && p.on_side(LayerKind::Copper, side))
}

/// The field of balls of a package, when it has one: by its name, or as all its numbered pads are round and numbered
/// as a grid
fn balls(layout: &Layout, f: &Footprint) -> Option<Region> {
    let numbered: Vec<&Pad> = lands(layout, f).filter(|p| !p.number.is_empty()).collect();
    let is_grid = || {
        numbered
            .iter()
            .all(|p| p.shape == "circle" && is_grid_number(&p.number))
    };
    if numbered.len() < BALLS_MIN || !(says_balls(&f.lib_id) || is_grid()) {
        return None;
    }
    around(&numbered)
}

/// The box around pads
fn around(pads: &[&Pad]) -> Option<Region> {
    let corners = pads.iter().flat_map(|p| {
        let half = p.size.x.max(p.size.y) / 2;
        [
            Pt::new(p.at.x - half, p.at.y - half),
            Pt::new(p.at.x + half, p.at.y + half),
        ]
    });
    let b = Rect::around(corners)?;
    Region::of_corners(vec![
        b.min,
        Pt::new(b.max.x, b.min.y),
        b.max,
        Pt::new(b.min.x, b.max.y),
    ])
}

/// Whether a part is so small and plain that it is normal under a BGA: the decoupling capacitors, and the resistors,
/// beads and diodes of its lines. Nothing is known of a part without a class.
fn is_normal_there(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_diode()
        || matches!(
            class,
            PartClass::Capacitor { polarized: false }
                | PartClass::FerriteBead
                | PartClass::Jumper
                | PartClass::Unknown
        )
}

/// A part on the board, with its field of balls when it is a BGA
struct Placed<'l> {
    part: PartId,
    f: &'l Footprint,
    balls: Option<Region>,
    /// Its body, else the box around its pads
    body: Option<Region>,
}

fn placed<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<Placed<'l>> {
    with_body(cx, layout)
        .into_iter()
        .map(|(part, f)| {
            let is_connector = cx.classes().get(part).is_connector();
            Placed {
                part,
                f,
                balls: balls(layout, f).filter(|_| !is_connector),
                body: body(f).or_else(|| around(&lands(layout, f).collect::<Vec<&Pad>>())),
            }
        })
        .collect()
}

/// The parts on the other side whose bodies lie under the balls of `bga`
fn opposite<'p>(cx: &Ctx, parts: &'p [Placed], index: usize) -> Vec<&'p Placed<'p>> {
    let bga = &parts[index];
    let Some(balls) = &bga.balls else {
        return Vec::new();
    };
    let is_under = |area: &Option<Region>| {
        area.as_ref()
            .and_then(|a| balls.shared(a))
            .is_some_and(|d| d.depth > TOUCH_NM)
    };
    parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.f.side != bga.f.side && p.part != bga.part)
        .filter(|(i, p)| match &p.balls {
            // Two BGAs over each other are one finding, that of the first
            Some(_) => *i > index && is_under(&p.balls),
            None => !is_normal_there(cx.classes().get(p.part)) && is_under(&p.body),
        })
        .map(|(_, p)| p)
        .collect()
}

impl Check for Lay47 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each part with a field of balls, as a candidate: the parts on the other side of the board whose bodies lie
    /// under it, other BGAs by their balls. Resistors, diodes, ferrite beads and capacitors without polarity are normal
    /// there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let b = cx.board();
        let parts = placed(cx, layout);
        let mut out = Vec::new();
        for (i, bga) in parts.iter().enumerate() {
            let others = opposite(cx, &parts, i);
            if others.is_empty() {
                continue;
            }
            let bgas = others.iter().filter(|p| p.balls.is_some());
            let bgas = designators(cx, bgas.map(|p| p.part));
            let names: Vec<&str> = others
                .iter()
                .map(|p| b.part(p.part).designator.as_str())
                .collect();
            let mut message = format!(
                "straight under the balls of {} on the {}: {}",
                b.part(bga.part).designator,
                side_name(bga.f.side),
                first_of(&names, NAMED_MAX)
            );
            if bgas.is_empty() {
                message.push_str("; reworking one of them heats the other");
            } else {
                message.push_str(&format!(
                    "; an X-ray picture shows the balls of {bgas} on top of them, and reworking one package heats the \
                     other"
                ));
            }
            out.push(
                cx.finding(&META)
                    .part(bga.part)
                    .parts(others.iter().map(|p| p.part))
                    .candidate()
                    .message(message)
                    .fact(
                        "package",
                        &bga.f.lib_id,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .input("package", &bga.f.lib_id)
                    .fix(
                        "move one of them, or waive the finding where the routing or the size of the board asks for \
                         the place",
                    )
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lay47));

#[cfg(test)]
mod tests {
    use super::{is_grid_number, says_balls};
    use crate::testing::{fingerprints, report_with, with_project};

    const SCHEMATIC: &str = "lay-47_under_a_bga";

    // U1 on the top with Y1 under it on the bottom, and U2 with the BGA U3 under it. Right: the capacitor C1 under U1,
    // Y2 beside U2 on the bottom, and Y3 under U4, whose pads are no balls.
    #[test]
    fn parts_under_the_balls() {
        let found = fingerprints(&super::Lay47, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-47:part U1|part Y1", "LAY-47:part U2|part U3"],
            "{found:?}"
        );
        let report = report_with(&super::Lay47, SCHEMATIC, &with_project(SCHEMATIC));
        assert!(report.findings.is_empty(), "candidates only");
    }

    #[test]
    fn packages_by_name_and_number() {
        for name in [
            "Package_BGA:BGA-144_13.0x13.0mm",
            "Vendor:WLCSP-36",
            "x:S-PBGA-N64",
        ] {
            assert!(says_balls(name), "{name}");
        }
        for name in ["Package_CSP:LFCSP-16-1EP_3x3mm", "Package_BGA_like:QFN-16"] {
            assert!(!says_balls(name), "{name}");
        }
        for number in ["A1", "AB12"] {
            assert!(is_grid_number(number), "{number}");
        }
        for number in ["1", "A", "", "EP", "GND1", "a1"] {
            assert!(!is_grid_number(number), "{number}");
        }
    }
}
