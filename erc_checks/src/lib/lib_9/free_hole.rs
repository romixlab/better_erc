//! Through-hole parts that also go in shifted, into free holes beside their own

use super::META;
use crate::library::model_entries::{board_file, groups};
use crate::{Ctx, Finding};
use erc_analysis::board::distance;
use erc_analysis::outline::is_via;
use erc_model::layout::{Footprint, Layout, Pad, Pt};

/// How far a part is shifted by at most, nm: two pins of a 2.54 mm header
const SHIFT_MAX_NM: f64 = 5_080_000.0;

/// How far a lead may stand from the middle of a hole that takes it, nm
const OFF_NM: f64 = 200_000.0;

/// How much narrower and how much wider than the lead's own hole a hole of similar size is, nm
const NARROWER_NM: i64 = 50_000;
const WIDER_NM: i64 = 300_000;

/// A hole by its middle and its width, of a slot the narrow side, nm
#[derive(Clone, Copy, Debug)]
struct Hole {
    at: Pt,
    width: i64,
}

impl Hole {
    fn of(pad: &Pad) -> Option<Hole> {
        let drill = pad.drill?;
        let width = if drill.y > 0 {
            drill.x.min(drill.y)
        } else {
            drill.x
        };
        (width > 0).then_some(Hole { at: pad.at, width })
    }

    /// Whether the lead of `own`, moved by `by`, goes into this hole as it goes into its own
    fn takes(&self, own: &Hole, by: Pt) -> bool {
        let moved = Pt::new(own.at.x + by.x, own.at.y + by.y);
        distance(self.at, moved) <= OFF_NM
            && (-NARROWER_NM..=WIDER_NM).contains(&(self.width - own.width))
    }
}

/// The holes of the board that no part has a lead in: those of footprints with nothing but holes without plating
fn free_holes(layout: &Layout) -> Vec<Hole> {
    layout
        .footprints
        .iter()
        .filter(|f| layout.pads_of(f).all(|p| p.kind == "np_thru_hole"))
        .flat_map(|f| layout.pads_of(f).filter_map(Hole::of))
        .collect()
}

/// The holes that leads and pegs of the part stand in; `None` for a part that is not held by its holes alone
fn own_holes(layout: &Layout, f: &Footprint) -> Option<Vec<Hole>> {
    let pads: Vec<Pad> = layout.pads_of(f).cloned().collect();
    let (drilled, flat): (Vec<&Pad>, Vec<&Pad>) = pads.iter().partition(|p| p.drill.is_some());
    let leaded = drilled
        .iter()
        .any(|p| p.kind == "thru_hole" && !p.number.is_empty());
    if !leaded || !flat.is_empty() {
        return None;
    }
    drilled
        .into_iter()
        .filter(|p| !is_via(p, &pads))
        .map(Hole::of)
        .collect()
}

/// The shortest way to shift the part so that each of its leads has a hole again, one of them a free one
fn shift(own: &[Hole], free: &[Hole]) -> Option<(Pt, Hole)> {
    let mut found: Option<(f64, Pt, Hole)> = None;
    for hole in free {
        for lead in own {
            let by = Pt::new(hole.at.x - lead.at.x, hole.at.y - lead.at.y);
            let far = distance(Pt::default(), by);
            // A free hole in the middle of an own one is that hole drawn twice
            if far <= OFF_NM || far > SHIFT_MAX_NM || found.is_some_and(|(f, ..)| f <= far) {
                continue;
            }
            let goes_in = |l: &Hole| own.iter().chain(free).any(|h| h.takes(l, by));
            if hole.takes(lead, by) && own.iter().all(goes_in) {
                found = Some((far, by, *hole));
            }
        }
    }
    found.map(|(_, by, hole)| (by, hole))
}

/// The library footprints of parts that can be put in shifted, each a candidate over its parts
pub(super) fn candidates(cx: &Ctx, layout: &Layout) -> Vec<Finding> {
    let free = free_holes(layout);
    if free.is_empty() {
        return Vec::new();
    }
    let u = cx.units();
    groups(cx, |_, f| {
        if f.attrs.board_only || f.attrs.exclude_from_bom {
            return None;
        }
        let (by, hole) = shift(&own_holes(layout, f)?, &free)?;
        Some(format!(
            "goes in {} beside its place too, with a lead in the free hole of {} at {}",
            u.len(distance(Pt::default(), by).round() as i64),
            u.len(hole.width),
            u.xy(hole.at.x, hole.at.y)
        ))
    })
    .into_iter()
    .map(|g| {
        cx.finding(&META)
            .parts(g.parts)
            .key("free hole")
            .message(format!("{} ({}): {}", g.lib_id, g.refs, g.what))
            .fact("free hole", &g.what, board_file(cx))
            .input("footprint", &g.lib_id)
            .input("free hole", &g.what)
            .fix(
                "move the free hole off the grid of the pins or give it another size; or draw the part's outline on \
                 the silk so that the right place shows",
            )
            .candidate()
            .build()
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_analysis::board::NM_PER_MM;

    fn hole(x: f64, y: f64, width: f64) -> Hole {
        Hole {
            at: erc_model::pt_mm(x, y),
            width: (width * NM_PER_MM) as i64,
        }
    }

    #[test]
    fn a_shift_needs_a_hole_for_every_lead() {
        let header = [hole(0.0, 0.0, 1.0), hole(0.0, 2.54, 1.0)];
        let by = |free: Hole| shift(&header, &[free]).map(|(by, _)| (by.x, by.y));
        assert_eq!(by(hole(0.0, 5.08, 1.0)), Some((0, 2_540_000)));
        // Beside the row, too small, far wider, and off the grid
        assert_eq!(by(hole(2.54, 0.0, 1.0)), None);
        assert_eq!(by(hole(0.0, 5.08, 0.8)), None);
        assert_eq!(by(hole(0.0, 5.08, 3.2)), None);
        assert_eq!(by(hole(0.0, 6.0, 1.0)), None);
    }

    // A mounting-hole footprint on the place of the part's own hole
    #[test]
    fn a_hole_drawn_twice_is_no_shift() {
        let header = [hole(0.0, 0.0, 1.0), hole(0.0, 2.54, 1.0)];
        assert!(shift(&header, &[hole(0.0, 0.0, 1.0)]).is_none());
        assert!(shift(&header, &[hole(0.1, 2.54, 1.0)]).is_none());
    }

    #[test]
    fn two_free_holes_take_a_part_beside_its_place() {
        let header = [hole(0.0, 0.0, 1.0), hole(0.0, 2.54, 1.0)];
        let free = [hole(3.0, 0.0, 1.1), hole(3.0, 2.54, 1.1)];
        assert!(shift(&header, &free).is_some());
        assert!(shift(&header, &[hole(0.0, 20.0, 1.0)]).is_none());
    }
}
