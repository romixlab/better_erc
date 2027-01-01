//! `LAY-46` Hole does not fit the lead

use super::NM_PER_MM;
use crate::libraries::{PinLead, READ};
use crate::meta::*;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::package::PadMount;
use erc_model::layout::{BoardData, Footprint, Layout, Pad};
use erc_model::{PartId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay46;

static META: CheckMeta = CheckMeta {
    id: "LAY-46",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Library),
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Drills),
        Need::Libraries,
    ],
    overlaps: &[],
    params: &[
        READ,
        Param {
            name: "room_min",
            default: 0.15,
            unit: "mm",
            doc: "how much wider than a round lead its finished hole is at least (IPC-2222, level C)",
            choices: &[],
        },
        Param {
            name: "room_max",
            default: 0.7,
            unit: "mm",
            doc: "how much wider than the lead, by its corners, the finished hole is at most (IPC-2222, level A and B)",
            choices: &[],
        },
    ],
};

/// By how much a lead must miss a limit to count, mm: the curves of a model are meshed to 0.02 mm
const ERROR_MM: f64 = 0.02;

/// The most pads a message names
const NAMED_MAX: usize = 8;

/// What is wrong between a hole and its lead
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// The lead does not go in
    Blocked,
    /// No room for the solder
    Tight,
    /// The part stands askew
    Loose,
    /// The lead ends inside the board
    Short,
}

/// A library footprint, what is wrong, and the numbers of the pads
type Key<'l> = (&'l str, Verdict, BTreeSet<&'l str>);

/// The settings, mm
struct Limits {
    room_min: f64,
    room_max: f64,
    thickness: Option<f64>,
}

/// A faulty hole, in µm, so that equal ones group
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Verdict {
    fault: Fault,
    hole: i64,
    lead: i64,
    reach: i64,
}

/// What is wrong with the hole of `pad` for its lead; `peg` for a shell tab or a mounting peg, which may be made to
/// clamp in its hole and to end inside the board
fn judge(hole_mm: f64, lead: &PinLead, peg: bool, limits: &Limits) -> Option<(Fault, f64)> {
    let room = |across: f64| hole_mm - across;
    if room(lead.narrow_mm) < -ERROR_MM {
        return Some((Fault::Blocked, lead.narrow_mm));
    }
    if peg {
        return None;
    }
    if lead.round && room(lead.narrow_mm) < limits.room_min - ERROR_MM {
        return Some((Fault::Tight, lead.narrow_mm));
    }
    if room(lead.wide_mm) > limits.room_max + ERROR_MM {
        return Some((Fault::Loose, lead.wide_mm));
    }
    let short = limits
        .thickness
        .is_some_and(|t| lead.reach_mm < t - ERROR_MM);
    short.then_some((Fault::Short, lead.wide_mm))
}

/// The holes of a footprint that do not fit, by what is wrong with them
fn faults<'l>(
    layout: &'l Layout,
    f: &'l Footprint,
    leads: &[PinLead],
    limits: &Limits,
) -> BTreeMap<Verdict, BTreeSet<&'l str>> {
    let pegs: Vec<String> = PadMount::of(layout, f)
        .map(|m| m.left_out.into_iter().map(|p| p.number).collect())
        .unwrap_or_default();
    let mut out: BTreeMap<Verdict, BTreeSet<&str>> = BTreeMap::new();
    for lead in leads {
        let Some(pad) = f.pads.get(lead.pad).map(|id| layout.pad(*id)) else {
            continue;
        };
        let Some(width) = hole_width(pad) else {
            continue;
        };
        let peg = pad.number.is_empty() || pegs.contains(&pad.number);
        if let Some((fault, across)) = judge(width, lead, peg, limits) {
            let micro = |mm: f64| (mm * 1000.0).round() as i64;
            let verdict = Verdict {
                fault,
                hole: micro(width),
                // Two pins of one model differ by the rounding of their corners
                lead: micro(across) / 10 * 10,
                reach: if fault == Fault::Short {
                    micro(lead.reach_mm)
                } else {
                    0
                },
            };
            out.entry(verdict).or_default().insert(&pad.number);
        }
    }
    out
}

/// The finished width of a soldered hole, of a slot its narrow side, mm. Press-fit pins are wider than their hole on
/// purpose.
fn hole_width(pad: &Pad) -> Option<f64> {
    let drill = pad.drill?;
    let width = if drill.y > 0 {
        drill.x.min(drill.y)
    } else {
        drill.x
    };
    let pressed = pad.property.as_deref() == Some("pad_prop_pressfit");
    (width > 0 && !pressed).then_some(width as f64 / NM_PER_MM)
}

impl Check for Lay46 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each plated hole against the lead that the shown 3D models have in it. One finding for a library footprint and
    /// a fault, over all its parts. Quiet where a model is missing or only partly read, and for a hole with no lead
    /// around its middle, which `LIB-24` reports.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let limits = Limits {
            room_min: cx.param(&META, "room_min"),
            room_max: cx.param(&META, "room_max"),
            thickness: layout
                .thickness
                .filter(|t| *t > 0)
                .map(|t| t as f64 / NM_PER_MM),
        };
        let components: BTreeSet<PartId> = cx.components().collect();
        let models = cx.footprint_models();
        let mut found: BTreeMap<Key, Vec<PartId>> = BTreeMap::new();
        for (f, models) in layout.footprints.iter().zip(models) {
            let Some(part) = f.part.filter(|p| components.contains(p)) else {
                continue;
            };
            for (verdict, pads) in faults(layout, f, &models.leads, &limits) {
                let key = (f.lib_id.as_str(), verdict, pads);
                found.entry(key).or_default().push(part);
            }
        }
        found
            .into_iter()
            .map(|((lib_id, verdict, pads), parts)| {
                finding(cx, layout, (lib_id, parts), verdict, &pads)
            })
            .collect()
    }
}

fn finding(
    cx: &Ctx,
    layout: &Layout,
    (lib_id, mut parts): (&str, Vec<PartId>),
    verdict: Verdict,
    pads: &BTreeSet<&str>,
) -> Finding {
    let b = cx.board();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let refs = designators(cx, parts.iter().copied());
    let mut pads: Vec<&str> = pads.iter().copied().filter(|n| !n.is_empty()).collect();
    pads.sort_by(|a, b| natural_cmp(a, b));
    let named = match pads.len() {
        0 => "a pad without a number".to_owned(),
        1 => format!("pad {}", pads[0]),
        _ => format!("pads {}", first_of(&pads, NAMED_MAX)),
    };
    let u = cx.units();
    let len = |micro: i64| u.len(micro * 1000);
    let (hole, lead) = (len(verdict.hole), len(verdict.lead));
    let who = format!("{refs} ({lib_id})");
    let (message, fix) = match verdict.fault {
        Fault::Blocked => (
            format!(
                "{who}: the lead of {named} is {lead} across and does not go into the hole of {hole}"
            ),
            "the hole that the datasheet recommends, or the right 3D model if its leads are wrong",
        ),
        Fault::Tight => (
            format!(
                "{who}: the hole of {named} is {hole} wide, only {} more than its round lead of {lead}",
                len(verdict.hole - verdict.lead)
            ),
            "a wider hole, so that the solder rises around the lead",
        ),
        Fault::Loose => (
            format!(
                "{who}: the hole of {named} is {hole} wide, {} more than its lead of {lead} across",
                len(verdict.hole - verdict.lead)
            ),
            "the hole that the datasheet recommends, so that the part stands straight and the solder fills the hole",
        ),
        Fault::Short => (
            format!(
                "{who}: the lead of {named} ends {} below the face of a board of {}",
                len(verdict.reach),
                u.len(layout.thickness.unwrap_or_default())
            ),
            "a part with longer leads or a thinner board, unless the lead is meant to end in the hole",
        ),
    };
    let board = Provenance::Board {
        file: layout.file.clone(),
    };
    let model = Provenance::Derived {
        rule: "the 3D model of the footprint, cut between the two faces of the board".into(),
    };
    let mut out = cx
        .finding(&META)
        .parts(parts)
        .key(format!("{:?}", verdict.fault))
        .key(pads.join(" "))
        .message(message)
        .fact("hole", &hole, board.clone())
        .fact("lead", &lead, model.clone())
        .input("footprint", lib_id)
        .input("hole", &hole)
        .input("lead", &lead)
        .fix(fix);
    let (min, max) = ("room_min", "room_max");
    let mm = |name: &str| u.len((cx.param(&META, name) * NM_PER_MM).round() as i64);
    out = match verdict.fault {
        Fault::Blocked => out,
        Fault::Tight => {
            out.severity(Severity::Warning)
                .fact(min, mm(min), cx.param_source(&META, min))
        }
        Fault::Loose => {
            out.severity(Severity::Warning)
                .fact(max, mm(max), cx.param_source(&META, max))
        }
        // A lead for solder paste in the hole may end inside the board
        Fault::Short => out
            .severity(Severity::Warning)
            .fact("reach", len(verdict.reach), model)
            .fact("board", u.len(layout.thickness.unwrap_or_default()), board)
            .input("reach", len(verdict.reach))
            .candidate(),
    };
    out.build()
}

inventory::submit!(Registered(&Lay46));

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        room_min: 0.15,
        room_max: 0.7,
        thickness: Some(1.6),
    };

    fn lead(across: f64, round: bool, reach: f64) -> PinLead {
        PinLead {
            pad: 0,
            narrow_mm: across,
            wide_mm: across,
            round,
            reach_mm: reach,
        }
    }

    fn fault(hole: f64, lead: &PinLead, peg: bool) -> Option<Fault> {
        judge(hole, lead, peg, &LIMITS).map(|(f, _)| f)
    }

    #[test]
    fn what_is_wrong_with_a_hole() {
        assert_eq!(
            fault(1.5, &lead(1.84, false, 3.0), false),
            Some(Fault::Blocked)
        );
        assert_eq!(fault(0.9, &lead(0.8, true, 3.0), false), Some(Fault::Tight));
        assert_eq!(fault(1.5, &lead(0.6, true, 3.0), false), Some(Fault::Loose));
        assert_eq!(fault(1.0, &lead(0.8, true, 1.2), false), Some(Fault::Short));
        assert_eq!(fault(1.0, &lead(0.8, true, 3.0), false), None);
    }

    // The usual header: pins of 0.64 mm square, 0.905 mm across, in holes of 1 mm. The solder rises beside the flats.
    #[test]
    fn a_square_pin_may_be_close() {
        assert_eq!(fault(1.0, &lead(0.905, false, 3.0), false), None);
    }

    // A tab of a shell may be short, and one that does not go in is wrong all the same
    #[test]
    fn pegs() {
        assert_eq!(fault(1.0, &lead(0.95, true, 1.0), true), None);
        assert_eq!(
            fault(1.0, &lead(1.2, true, 1.0), true),
            Some(Fault::Blocked)
        );
    }

    // J1: pins of 1.3 mm square in holes of 1.5 mm. J2: the same pins in holes of 2 mm (right). J3: pins of 0.5 mm
    // square in holes of 1.5 mm. J4: pins that end 1.2 mm deep in the board of 1.6 mm. J5: a model that is missing, so
    // nothing is judged. J6: a body that stands in the board around both holes, so its leads are not seen.
    #[test]
    fn holes_and_leads() {
        let found: Vec<String> = crate::testing::fingerprints(&Lay46, "lay-46_holes_and_leads");
        let of = |part: &str| found.iter().filter(|f| f.contains(part)).count();
        assert_eq!(found.len(), 3, "{found:?}");
        for part in ["part J1", "part J3", "part J4"] {
            assert_eq!(of(part), 1, "{part}: {found:?}");
        }
    }
}
