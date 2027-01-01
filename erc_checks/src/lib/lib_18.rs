//! `LIB-18` Footprint mirrored from a bottom view

use super::model_entries::{board_file, groups_by_index};
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::{Ctx, Finding};
use erc_model::layout::{BoardData, FootprintId, LayerKind, Pad, Pt};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

pub struct Lib18;

static META: CheckMeta = CheckMeta {
    id: "LIB-18",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Board(BoardData::Pads)],
    overlaps: &[],
    params: &[],
};

/// From this many leads on, every package of the families [`PackagePins`] reads has them numbered counter-clockwise.
/// Leadless packages with three pads have no common order.
const LEADS_MIN: u32 = 4;

/// Packages with two leads on one side and the third on the other, all numbered alike
const THREE_LEADS: &[&str] = &[
    "SOT-23",
    "SOT-23-3",
    "TSOT-23",
    "TSOT-23-3",
    "SOT-23W",
    "SOT-323",
    "SOT-346",
    "SOT-416",
    "SOT-523",
    "SOT-723",
    "SC-59",
    "SC-70",
    "SC-70-3",
];

/// Packages whose name does not state the count of their leads, which go around counter-clockwise. The `R` of
/// `SOT-143R` stands for the reverse order, so it is another word.
const FIXED_LEADS: &[(&str, u32)] = &[
    ("SOT-143", 4),
    ("SOT-553", 5),
    ("SOT-563", 6),
    ("SOT-665", 5),
    ("SOT-666", 6),
    ("SOT-963", 6),
];

/// What stands before the family in the package names that some makers use: the outline of JESD30
/// (`S-PVQFN-N14`, `R-PDSO-G8`) and Infineon's `PG-TDSON-8`
const MAKERS_PREFIXES: &[&str] = &["S-", "R-", "PG-"];

/// Endings of the families in such names whose leads go around counter-clockwise
const MAKERS_FAMILIES: &[&str] = &["QFN", "DFN", "SON", "DSO", "QFP"];

/// The leads that a maker's own package name states; a number after them is a variant (`PG-DSO-8-27`)
fn makers_leads(word: &str) -> Option<u32> {
    let name = MAKERS_PREFIXES
        .iter()
        .find_map(|prefix| word.strip_prefix(prefix))?;
    let mut parts = name.split('-');
    let family = parts.next()?;
    if !MAKERS_FAMILIES.iter().any(|f| family.ends_with(f)) {
        return None;
    }
    let count = parts.next()?;
    // The letter is the form of the leads
    count.strip_prefix(['N', 'G']).unwrap_or(count).parse().ok()
}

/// Packages with their leads in a row at one side and a tab at the other, by what stands before the count of leads
const TABBED: &[&str] = &[
    "TO-252", "TO-263", "SOT-223", "DPAK", "D2PAK", "PG-TO252", "PG-TO263",
];

/// How much larger than a lead's pad the pad of a tab is at least
const TAB_MIN: f64 = 2.0;

/// The smallest turn from one lead to the next that has a direction, radians
const TURN_MIN: f64 = 1e-6;

/// How the pads of a package are numbered, by its name
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Numbering {
    /// 1 to this number, counter-clockwise around the package seen from the top
    Around(u32),
    /// A letter for the row and a number for the column: with A1 at the top left, letters go down and numbers to the
    /// right
    Grid,
    /// From the left to the right with the tab away from the reader, seen from the top; the tab has any number
    Tabbed,
}

impl Numbering {
    /// `None` for a name that tells no package with a common order, or that states the other order
    pub(super) fn of(lib_id: &str) -> Option<Numbering> {
        let name = lib_id.rsplit(':').next()?;
        let lower = name.to_lowercase();
        if lower.contains("reverse") || lower.contains("clockwise") {
            return None;
        }
        let leads = PackagePins::of_footprint(name)
            .map(|p| p.leads)
            .or_else(|| name.split('_').find_map(makers_leads))
            .filter(|n| *n >= LEADS_MIN);
        if let Some(leads) = leads {
            return Some(Numbering::Around(leads));
        }
        if name.split('_').any(|word| THREE_LEADS.contains(&word)) {
            return Some(Numbering::Around(3));
        }
        let tabbed = |word: &str| {
            TABBED.iter().any(|family| {
                word.strip_prefix(family)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
            })
        };
        if name.split('_').any(tabbed) {
            return Some(Numbering::Tabbed);
        }
        let fixed = |word: &str| FIXED_LEADS.iter().find(|(name, _)| *name == word);
        if let Some((_, leads)) = name.split('_').find_map(fixed) {
            return Some(Numbering::Around(*leads));
        }
        ["BGA", "CSP", "WLP", "LGA"]
            .iter()
            .any(|grid| name.contains(grid))
            .then_some(Numbering::Grid)
    }
}

/// Whether leads 1, 2, 3... go around their middle in one direction: `Some(true)` for clockwise seen from the top
/// (y points down), `None` where they jump to and fro
fn clockwise(leads: &[Pt]) -> Option<bool> {
    let middle = |of: fn(&Pt) -> i64| {
        let least = leads.iter().map(of).min()?;
        let most = leads.iter().map(of).max()?;
        Some((least as f64 + most as f64) / 2.0)
    };
    let (cx, cy) = (middle(|p| p.x)?, middle(|p| p.y)?);
    let angles: Vec<f64> = leads
        .iter()
        .map(|p| (p.y as f64 - cy).atan2(p.x as f64 - cx))
        .collect();
    let turns: Vec<f64> = angles
        .iter()
        .zip(angles.iter().cycle().skip(1))
        .map(|(a, b)| (b - a + PI).rem_euclid(TAU) - PI)
        .collect();
    let once = (turns.iter().sum::<f64>().abs() - TAU).abs() < 1e-3;
    if once && turns.iter().all(|t| *t > TURN_MIN) {
        Some(true)
    } else if once && turns.iter().all(|t| *t < -TURN_MIN) {
        Some(false)
    } else {
        None
    }
}

/// `B12` as its row and column
fn row_and_column(number: &str) -> Option<(&str, u32)> {
    let digits = number.find(|c: char| c.is_ascii_digit())?;
    let (row, column) = number.split_at(digits);
    let letters = !row.is_empty() && row.bytes().all(|b| b.is_ascii_uppercase());
    letters.then_some((row, column.parse().ok()?))
}

/// Whether every ball with a next one in its row and in its column has them in the mirrored order; `None` where the
/// balls disagree or none has both
fn mirrored_grid(balls: &BTreeMap<(&str, u32), Pt>) -> Option<bool> {
    // `B` comes before `AA`
    let mut rows: Vec<&str> = balls.keys().map(|(row, _)| *row).collect();
    rows.sort_by_key(|row| (row.len(), *row));
    rows.dedup();
    let columns: BTreeSet<u32> = balls.keys().map(|(_, column)| *column).collect();
    let mut seen = BTreeSet::new();
    for ((row, column), at) in balls {
        let along = columns
            .range(column + 1..)
            .find_map(|c| balls.get(&(*row, *c)));
        let down = rows
            .iter()
            .skip_while(|r| *r != row)
            .skip(1)
            .find_map(|r| balls.get(&(*r, *column)));
        let Some((along, down)) = along.zip(down) else {
            continue;
        };
        let (ax, ay) = ((along.x - at.x) as f64, (along.y - at.y) as f64);
        let (dx, dy) = ((down.x - at.x) as f64, (down.y - at.y) as f64);
        seen.insert(ax * dy - ay * dx < 0.0);
    }
    match (seen.first(), seen.len()) {
        (Some(mirrored), 1) => Some(*mirrored),
        _ => None,
    }
}

/// The largest copper pad of each number: beside it a lead may have a via or a second land pattern
fn largest(pads: &[Pad]) -> BTreeMap<&str, &Pad> {
    let mut out: BTreeMap<&str, &Pad> = BTreeMap::new();
    for pad in pads.iter().filter(|p| {
        matches!(p.kind.as_str(), "smd" | "thru_hole")
            && !p.number.is_empty()
            && p.has(LayerKind::Copper)
    }) {
        let kept = out.entry(&pad.number).or_insert(pad);
        if area(pad) > area(kept) {
            *kept = pad;
        }
    }
    out
}

fn area(pad: &Pad) -> f64 {
    pad.size.x as f64 * pad.size.y as f64
}

/// Whether the leads of a package with a tab go from right to left with the tab away from the reader, seen from the top
/// (y points down); `None` without a tab or without two leads beside it
fn mirrored_row(pads: &BTreeMap<&str, &Pad>) -> Option<bool> {
    let (tab_number, tab) = pads
        .iter()
        .max_by(|(_, a), (_, b)| area(a).total_cmp(&area(b)))?;
    let leads: BTreeMap<u32, Pt> = pads
        .iter()
        .filter(|(number, pad)| *number != tab_number && area(pad) * TAB_MIN <= area(tab))
        .filter_map(|(number, pad)| Some((number.parse().ok()?, pad.at)))
        .collect();
    let (&first, &last) = (leads.values().next()?, leads.values().next_back()?);
    // Every lead must follow the one before it
    let along = |p: &Pt| {
        let (dx, dy) = ((last.x - first.x) as f64, (last.y - first.y) as f64);
        (p.x - first.x) as f64 * dx + (p.y - first.y) as f64 * dy
    };
    let places: Vec<f64> = leads.values().map(along).collect();
    if places.len() < 2 || !places.windows(2).all(|w| w[0] < w[1]) {
        return None;
    }
    let (ax, ay) = ((last.x - first.x) as f64, (last.y - first.y) as f64);
    let middle = (
        (first.x + last.x) as f64 / 2.0,
        (first.y + last.y) as f64 / 2.0,
    );
    let (tx, ty) = (tab.at.x as f64 - middle.0, tab.at.y as f64 - middle.1);
    let side = ax * ty - ay * tx;
    (side != 0.0).then_some(side > 0.0)
}

/// The number of the pad that stands alone of three, opposite the two that are nearest to each other
fn lone_lead(pads: &BTreeMap<&str, &Pad>) -> Option<String> {
    let all: Vec<(&str, Pt)> = pads.iter().map(|(n, p)| (*n, p.at)).collect();
    let &[a, b, c] = all.as_slice() else {
        return None;
    };
    let far = |p: Pt, q: Pt| ((p.x - q.x) as f64).hypot((p.y - q.y) as f64);
    let mut opposite = [
        (far(b.1, c.1), a.0),
        (far(a.1, c.1), b.0),
        (far(a.1, b.1), c.0),
    ];
    opposite.sort_by(|x, y| x.0.total_cmp(&y.0));
    (opposite[0].0 < opposite[1].0).then(|| opposite[0].1.to_owned())
}

/// Whether a footprint's numbers are the mirror image of its package's; `None` where the pads follow neither order
fn is_mirrored(numbering: Numbering, pads: &BTreeMap<&str, &Pad>) -> Option<bool> {
    match numbering {
        Numbering::Around(leads) => {
            let at: Vec<Pt> = (1..=leads)
                .map(|n| pads.get(n.to_string().as_str()).map(|p| p.at))
                .collect::<Option<_>>()?;
            clockwise(&at)
        }
        Numbering::Grid => {
            let balls: BTreeMap<(&str, u32), Pt> = pads
                .iter()
                .filter_map(|(number, pad)| Some((row_and_column(number)?, pad.at)))
                .collect();
            mirrored_grid(&balls)
        }
        Numbering::Tabbed => mirrored_row(pads),
    }
}

/// Whether each pad of a footprint is known to be the lead of its number, as the maker of its package counts them:
/// `Some(false)` for the mirror image and for three leads counted from another one
pub(super) fn numbered_as_package(numbering: Numbering, pads: &[Pad]) -> Option<bool> {
    let pads = largest(pads);
    let right = !is_mirrored(numbering, &pads)?;
    if numbering == Numbering::Around(3) {
        return Some(right && lone_lead(&pads)? == "3");
    }
    Some(right)
}

/// What is wrong with a footprint's numbers when they are the mirror image of its package's
fn mirrored(numbering: Numbering, pads: &[Pad]) -> Option<String> {
    if !is_mirrored(numbering, &largest(pads))? {
        return None;
    }
    Some(match numbering {
        Numbering::Around(leads) => format!(
            "pads 1 to {leads} go clockwise seen from the top, and the leads of this package counter-clockwise"
        ),
        Numbering::Grid => {
            "with row A at the top, the column numbers go from right to left seen from the top, and those of this \
             package from left to right"
                .to_owned()
        }
        Numbering::Tabbed => {
            "with the tab at the top, the leads are numbered from right to left seen from the top, and those of this \
             package from left to right"
                .to_owned()
        }
    })
}

impl Check for Lib18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint named after a package whose pads have one order everywhere, against that order as the
    /// library draws it (a footprint on the back is turned to the front first): one finding per footprint over all
    /// its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        groups_by_index(cx, |i, _, f| {
            let numbering = Numbering::of(&f.lib_id)?;
            let local = layout.local_footprint(FootprintId::from_index(i));
            mirrored(numbering, &local.pads)
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}) is the mirror image of its package: {}",
                    g.lib_id, g.refs, g.what
                ))
                .fact("pad order", "mirrored", board_file(cx))
                .input("footprint", &g.lib_id)
                .input("pad order", &g.what)
                .fix(
                    "draw the pads from the top view of the package, or mirror the bottom view first; then update the \
                     board from the library and route the part again",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib18));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_with_a_common_order() {
        for (name, wanted) in [
            (
                "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
                Some(Numbering::Around(8)),
            ),
            ("Package_TO_SOT_SMD:SOT-23", Some(Numbering::Around(3))),
            (
                "Package_TO_SOT_SMD:SOT-323_SC-70",
                Some(Numbering::Around(3)),
            ),
            (
                "Package_TO_SOT_SMD:SOT-353_SC-70-5",
                Some(Numbering::Around(5)),
            ),
            (
                "Package_BGA:BGA-9_1.6x1.6mm_Layout3x3_P0.5mm",
                Some(Numbering::Grid),
            ),
            (
                "Package_CSP:LFCSP-16-1EP_3x3mm_P0.5mm_EP1.6x1.6mm",
                Some(Numbering::Around(16)),
            ),
            ("Package_TO_SOT_SMD:SOT-563", Some(Numbering::Around(6))),
            (
                "Package_DFN_QFN:Texas_S-PX2QFN-14",
                Some(Numbering::Around(14)),
            ),
            (
                "Package_TO_SOT_SMD:Texas_R-PDSO-N6_DRL-6",
                Some(Numbering::Around(6)),
            ),
            (
                "Vendor:Infineon_PG-TDSON-8_6.15x5.15mm",
                Some(Numbering::Around(8)),
            ),
            ("Vendor:Infineon_PG-DSO-8-27", Some(Numbering::Around(8))),
            ("Vendor:Texas_S-PBGA-N64", Some(Numbering::Grid)),
            ("Vendor:Infineon_PG-TO252-3", Some(Numbering::Tabbed)),
            ("Package_TO_SOT_SMD:SOT-143R", None),
            ("Package_SO:TSOP-I-32_18.4x8mm_P0.5mm_Reverse", None),
            ("Package_DFN_QFN:DFN-3_1x1mm_P0.65mm", None),
            ("Package_TO_SOT_SMD:TO-263-2", Some(Numbering::Tabbed)),
            (
                "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
                Some(Numbering::Tabbed),
            ),
            ("Package_TO_SOT_SMD:TO-252AA", None),
        ] {
            assert_eq!(Numbering::of(name), wanted, "{name}");
        }
    }

    #[test]
    fn directions() {
        let around = [(-1, -1), (-1, 1), (1, 1), (1, -1)].map(|(x, y)| Pt::new(x, y));
        assert_eq!(clockwise(&around), Some(false));
        let mut back = around;
        back.reverse();
        assert_eq!(clockwise(&back), Some(true));
        // Two rows numbered to and fro, as on a header
        let header = [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(x, y)| Pt::new(x, y));
        assert_eq!(clockwise(&header), None);
    }

    #[test]
    fn ball_names() {
        assert_eq!(row_and_column("A1"), Some(("A", 1)));
        assert_eq!(row_and_column("AB12"), Some(("AB", 12)));
        assert_eq!(row_and_column("12"), None);
        assert_eq!(row_and_column("EP"), None);
    }

    // U1: SOIC-8 drawn from below. Q1: the same mistake on a SOT-23. U3: a BGA with its columns from right to left.
    // U5: an LFCSP, which is no ball grid. U6: a maker's package name. Right: U2 (SOIC-8), Q2 (SOT-23 on the back of
    // the board), U4 (BGA), U7 (a maker's package name), J1 (a header numbered clockwise).
    #[test]
    fn mirrored_footprints() {
        let found = crate::testing::fingerprints(&Lib18, "lib-18_mirrored_footprint");
        assert_eq!(
            found,
            [
                "LIB-18:part Q1",
                "LIB-18:part U1",
                "LIB-18:part U3",
                "LIB-18:part U5",
                "LIB-18:part U6"
            ],
            "{found:?}"
        );
    }

    // Q1 and U1: a TO-252 and a SOT-223 drawn from below. Right: Q2, Q3 (on the back of the board) and U2.
    #[test]
    fn mirrored_packages_with_a_tab() {
        assert_eq!(
            crate::testing::fingerprints(&Lib18, "lib-18_tabbed_footprint"),
            ["LIB-18:part Q1", "LIB-18:part U1"]
        );
    }
}
