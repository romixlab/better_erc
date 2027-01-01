//! `LAY-36` Pad without a mask opening or paste

use crate::meta::*;
use crate::rf::rf_ports::is_antenna;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::copper::pads_gap;
use erc_analysis::board::solder::{Openings, opens};
use erc_analysis::package::{Mount, PadMount};
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pad, Side};
use erc_model::{PartClass, PartId, Provenance, natural_cmp};
use std::collections::BTreeMap;

pub struct Lay36;

static META: CheckMeta = CheckMeta {
    id: "LAY-36",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Mask),
    ],
    overlaps: &[],
    params: &[],
};

/// The most pads a message names
const NAMED_MAX: usize = 6;

/// What a pad lacks, the worst first
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Lack {
    Mask,
    /// Other pads of the part have paste, or a machine places the part
    Paste,
    /// No pad of the part has a mask opening, and the file does not say whether the part is one to solder
    MaskUnsure,
    /// No pad of the part has paste, which may be on purpose
    PasteUnsure,
}

impl Lack {
    fn kind(self) -> LayerKind {
        match self {
            Lack::Mask | Lack::MaskUnsure => LayerKind::Mask,
            Lack::Paste | Lack::PasteUnsure => LayerKind::Paste,
        }
    }
}

/// What is open on each side of the board, in the order of [`Side::BOTH`]
struct Open {
    mask: [Openings; 2],
    /// `None` where the file does not state the paste
    paste: Option<[Openings; 2]>,
}

impl Open {
    fn of(layout: &Layout) -> Open {
        let both = |kind| Side::BOTH.map(|side| Openings::of(layout, kind, side));
        Open {
            mask: both(LayerKind::Mask),
            paste: layout
                .states
                .has(BoardData::Paste)
                .then(|| both(LayerKind::Paste)),
        }
    }

    /// Whether a pad has an opening over it, of its own or not; `None` where the file does not say
    fn over(&self, layout: &Layout, pad: &Pad, kind: LayerKind, side: Side) -> Option<bool> {
        let all = match kind {
            LayerKind::Mask => &self.mask,
            _ => self.paste.as_ref()?,
        };
        let on = &all[usize::from(side == Side::Back)];
        Some(opens(layout, pad, kind, side) || on.over(pad))
    }
}

/// A pad of copper alone that a lead or a contact goes to
fn is_contact(pad: &Pad) -> bool {
    matches!(pad.kind.as_str(), "smd" | "connect")
        && !pad.number.is_empty()
        && !pad
            .property
            .as_deref()
            .is_some_and(|p| p.starts_with("pad_prop_fiducial"))
}

/// Whether a pad is one that the oven solders: no edge contact, no test pad, no castellated edge
fn is_soldered(pad: &Pad) -> bool {
    pad.kind == "smd"
        && !matches!(
            pad.property.as_deref(),
            Some("pad_prop_testpoint" | "pad_prop_castellated")
        )
}

/// Whether the pin of a pad connects to another one: a pad that connects nothing may be under the mask on purpose
fn is_used(cx: &Ctx, part: PartId, pad: &Pad) -> bool {
    let b = cx.board();
    b.pins_by_number(part, &pad.number)
        .filter_map(|pin| b.pin(pin).net)
        .any(|net| b.net(net).pins.len() > 1)
}

/// Whether a part without any paste may be one that needs none: pressed or screwed on, or contacts under a key
fn may_need_none(class: PartClass) -> bool {
    class.is_connector()
        || matches!(
            class,
            PartClass::Switch { .. } | PartClass::Battery | PartClass::Unknown
        )
}

/// The pads of a part that have to be open, each with its side: that of the part, or the other one for a number that
/// is only there, as on a connector over the edge of the board
fn contacts<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    f: &'l Footprint,
    part: PartId,
) -> Vec<(&'l Pad, Side)> {
    let pads: Vec<&Pad> = layout.pads_of(f).filter(|p| is_contact(p)).collect();
    let on = |p: &Pad, side| p.on_side(LayerKind::Copper, side);
    pads.iter()
        .filter_map(|pad| {
            let near = pads.iter().any(|p| p.number == pad.number && on(p, f.side));
            let side = if near { f.side } else { f.side.other() };
            on(pad, side).then_some((*pad, side))
        })
        .filter(|(pad, _)| is_used(cx, part, pad))
        .collect()
}

/// What the pads of a part lack, by what is missing
fn lacks(
    cx: &Ctx,
    layout: &Layout,
    open: &Open,
    f: &Footprint,
    part: PartId,
) -> BTreeMap<Lack, Vec<String>> {
    let pads = contacts(cx, layout, f, part);
    // A pad may be drawn in several pieces that touch: an opening over one of them opens the pad
    let over = |pad: &Pad, side: Side, kind: LayerKind| -> Option<bool> {
        let mut pieces = layout.pads_of(f).filter(|p| {
            std::ptr::eq(*p, pad)
                || p.number == pad.number
                    && p.on_side(LayerKind::Copper, side)
                    && pads_gap(p, pad) <= 0.0
        });
        open.over(layout, pad, kind, side)?;
        Some(pieces.any(|p| open.over(layout, p, kind, side) == Some(true)))
    };
    let sure = layout.states.has(BoardData::Library);
    let mask: Vec<bool> = pads
        .iter()
        .map(|(p, side)| over(p, *side, LayerKind::Mask) != Some(false))
        .collect();
    let paste: Vec<Option<bool>> = pads
        .iter()
        .map(|(p, side)| over(p, *side, LayerKind::Paste))
        .collect();
    let any_mask = mask.contains(&true);
    let any_paste = paste.contains(&Some(true));
    let by_hand = f.attrs.exclude_from_pos_files
        || PadMount::of(layout, f).is_some_and(|m| m.mount == Mount::Tht);
    let mut out: BTreeMap<Lack, Vec<String>> = BTreeMap::new();
    for (i, (pad, _)) in pads.iter().enumerate() {
        let lack = if !mask[i] {
            if any_mask || sure {
                Lack::Mask
            } else {
                Lack::MaskUnsure
            }
        } else if paste[i] != Some(false) || !is_soldered(pad) {
            continue;
        } else if any_paste {
            Lack::Paste
        } else if by_hand {
            continue;
        } else if !sure || may_need_none(cx.classes().get(part)) {
            Lack::PasteUnsure
        } else {
            Lack::Paste
        };
        let numbers = out.entry(lack).or_default();
        if !numbers.contains(&pad.number) {
            numbers.push(pad.number.clone());
        }
    }
    for numbers in out.values_mut() {
        numbers.sort_by(|a, b| natural_cmp(a, b));
    }
    out
}

/// Whether a part is one that is soldered on or plugged into. A printed antenna, a net tie and a solder jumper are
/// drawn in copper as they should be, and the mask over test points is TEST-7's.
fn is_mounted(cx: &Ctx, f: &Footprint, part: PartId) -> bool {
    let class = cx.classes().get(part);
    let drawn = f.attrs.board_only || f.attrs.exclude_from_bom || !cx.view().in_bom(part);
    cx.board().is_component(part)
        && cx.fitted(part)
        && (!drawn || class.is_connector())
        && !class.is_mechanical()
        && !matches!(
            class,
            PartClass::TestPoint | PartClass::NetTie | PartClass::Jumper
        )
        && !is_antenna(cx, part)
}

/// The finding on what the pads of one library footprint lack
fn finding(cx: &Ctx, layout: &Layout, of: &Group, parts: &[PartId]) -> Finding {
    let pads = match of.numbers.as_slice() {
        [one] => format!("pad {one}"),
        many => format!("pads {}", first_of(many, NAMED_MAX)),
    };
    let names = designators(cx, parts.iter().copied());
    let who = if of.lib_id.is_empty() {
        names
    } else {
        format!("{} ({names})", of.lib_id)
    };
    let (message, fact, fix) = match of.lack.kind() {
        LayerKind::Mask => (
            format!("{who}: no opening in the solder mask over {pads}"),
            "mask",
            "add the mask layer of their side to these pads, and the paste layer where the oven solders them; \
             check the margins where they have it",
        ),
        _ => (
            format!("{who}: no solder paste on {pads}"),
            "paste",
            "add the paste layer of their side to these pads, or a pad on that layer alone over each of them",
        ),
    };
    let built = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .key(fact)
        .message(message)
        .fact(
            fact,
            format!("no opening over {pads}"),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fix(fix);
    match of.lack {
        Lack::Mask => built,
        Lack::Paste => built.severity(Severity::Warning),
        Lack::MaskUnsure | Lack::PasteUnsure => built.candidate(),
    }
    .build()
}

/// What the placements of one library footprint have in common
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Group {
    lib_id: String,
    lack: Lack,
    numbers: Vec<String>,
    /// The part itself where the file gives no footprint name
    alone: Option<PartId>,
}

impl Check for Lay36 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted part with a surface pad on a net that nothing opens the mask over, or that the oven solders and
    /// that has no paste; one finding per library footprint and kind, over all its placements. A pad without an
    /// opening in the mask is not reported for its paste too.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let open = Open::of(layout);
        if open.paste.is_none() {
            cx.note(format!(
                "LAY-36 looks at the solder mask only: {} does not state {}",
                layout.file,
                BoardData::Paste.what()
            ));
        }
        let mut groups: BTreeMap<Group, Vec<PartId>> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| is_mounted(cx, f, *p)) else {
                continue;
            };
            for (lack, numbers) in lacks(cx, layout, &open, f, part) {
                let group = Group {
                    lib_id: f.lib_id.clone(),
                    lack,
                    numbers,
                    alone: f.lib_id.is_empty().then_some(part),
                };
                groups.entry(group).or_default().push(part);
            }
        }
        groups
            .iter()
            .map(|(of, parts)| finding(cx, layout, of, parts))
            .collect()
    }
}

inventory::submit!(Registered(&Lay36));

#[cfg(test)]
mod tests {
    use crate::testing::{design, report_with};
    use crate::{Report, RunOptions, run_with};
    use erc_model::layout::BoardData;

    const SCHEMATIC: &str = "lay-36_closed_pads";

    fn names(findings: &[crate::Finding]) -> Vec<String> {
        let mut out: Vec<String> = findings
            .iter()
            .map(|f| format!("{} {}", f.severity, f.fingerprint_names()))
            .collect();
        out.sort();
        out
    }

    /// The report on the board when its file leaves these kinds of data out
    fn without(data: &[BoardData]) -> Report {
        let mut design = design(SCHEMATIC);
        let layout = design.boards[0].layout.as_mut().unwrap();
        for d in data {
            layout.states.remove(*d);
        }
        run_with(&[&super::Lay36], &design, &RunOptions::default()).unwrap()
    }

    // R1, R2: pads on copper alone. U1: no paste on pad 3. U4: a margin closes the mask over pad 2. J1: no pad has
    // paste. Right: R3 (all layers), R4 (not fitted), U2 (paste in panes), U3 (openings drawn as shapes), U5 (bare
    // copper on the other side), U6 (pad 2 connects nothing), J2 (edge contacts), TP1, JP1, AE1 (drawn in copper).
    #[test]
    fn closed_pads() {
        let report = report_with(&super::Lay36, SCHEMATIC, &RunOptions::default());
        assert_eq!(
            names(&report.findings),
            [
                "error LAY-36:part R1|part R2",
                "error LAY-36:part U4",
                "warning LAY-36:part U1"
            ]
        );
        assert_eq!(names(&report.candidates).len(), 1);
        assert!(
            report.candidates[0]
                .fingerprint_names()
                .ends_with("part J1")
        );
    }

    #[test]
    fn a_file_without_paste_still_has_its_mask_checked() {
        let report = without(&[BoardData::Paste]);
        let found = names(&report.findings);
        assert_eq!(
            found,
            ["error LAY-36:part R1|part R2", "error LAY-36:part U4"]
        );
        assert!(report.candidates.is_empty());
        let said =
            |n: &crate::report::Note| n.message.contains("LAY-36 looks at the solder mask only");
        assert!(report.notes.iter().any(said));
    }

    /// Without the attributes of the footprints, R1 and R2 may be drawn in copper on purpose
    #[test]
    fn a_file_without_attributes_gives_candidates() {
        let report = without(&[BoardData::Library]);
        assert!(
            !names(&report.findings)
                .iter()
                .any(|n| n.contains("part R1"))
        );
        assert!(
            names(&report.candidates)
                .iter()
                .any(|n| n.contains("part R1|part R2"))
        );
    }
}
