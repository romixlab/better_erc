//! `LAY-45` Stub on a fast net

use super::NM_PER_MM;
use super::lay_43::{MATCHING_OHMS_MAX, driver, pads, rise, shown, shown_time};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::path::{Branch, Path};
use erc_analysis::conduction::Element;
use erc_analysis::fast::{FastNet, Link, Role};
use erc_model::layout::{BoardData, PadId, Pt};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay45;

static META: CheckMeta = CheckMeta {
    id: "LAY-45",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "pair_stub",
            default: 5.08,
            unit: "mm",
            doc: "the longest branch on a line of a differential pair of USB 2.0 speed or slower",
            choices: &[],
        },
        Param {
            name: "rise_time",
            default: 1.0,
            unit: "ns",
            doc: "how long an edge takes at a driver whose part data and net state nothing; a branch of a single line \
                  that only this makes too long is a candidate",
            choices: &[],
        },
    ],
};

/// The part of the rise time that a branch of a single line may take, one way
const RISE_SHARE: f64 = 1.0 / 6.0;

/// The longest branch on a gigabit pair, nm: 15 mil
const GIGABIT_STUB_NM: f64 = 15.0 * 25_400.0;
const GIGABIT: &str =
    "TI SPRAAR7J, tables A-1 to A-7: no stubs on a pair; 3.6: a via stub below 15 mils";
const USB2: &str = "TI SWCA124, 2.13";

/// The largest resistor that ends a line or stands in series with it; a larger one only holds its level, Ω
const TERMINATION_OHMS_MAX: f64 = 330.0;

/// How many pads may end the ways of a net for all of them to be compared
const ENDS_MAX: usize = 16;

/// What the pad of a part is for a line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// A chip, a connector or a part in series: the signal goes there
    End,
    /// A test point, a part that is not fitted, or a large resistor to anywhere: the signal has no business there
    Hanging,
    /// A protection or a capacitor to ground, which other checks place, a resistor whose value does not read, or a part
    /// nothing is known of
    Other,
}

fn stop(cx: &Ctx, board: &BoardCopper, net: NetId, pad: PadId) -> Stop {
    let layout = board.layout();
    let Some(part) = layout.footprint(layout.pad(pad).footprint).part else {
        return Stop::Other;
    };
    let class = cx.classes().get(part);
    if class == PartClass::TestPoint || !cx.fitted(part) {
        return Stop::Hanging;
    }
    if class.is_ic() || class.is_connector() || class.is_transistor() {
        return Stop::End;
    }
    let mut out = Stop::Other;
    for edge in cx.conduction().edges_at(net).filter(|e| e.part == part) {
        let to_power = cx.power().is_power_net(edge.far(net));
        match edge.element {
            Element::Resistor(Some(ohms)) if ohms > TERMINATION_OHMS_MAX => {
                out = Stop::Hanging;
            }
            Element::Resistor(Some(_)) => return Stop::End,
            Element::Capacitor(_) | Element::Inductor | Element::Ferrite | Element::Short
                if !to_power =>
            {
                return Stop::End;
            }
            _ => {}
        }
    }
    if class == PartClass::Oscillator {
        Stop::End
    } else {
        out
    }
}

/// What makes a branch too long
enum Limit {
    Edge {
        ps: f64,
        stated: bool,
        source: Provenance,
    },
    Pair(Provenance),
}

/// A net with fast edges
struct FastLine {
    /// Why it is fast. Behind a series resistor the net is the one behind it.
    fast: FastNet,
    /// The part that drives it, over the resistor too
    driver: Option<PartId>,
}

/// The fast nets, and the nets of clocks behind a series resistor, which [`erc_analysis::fast`] leaves out
fn fast_lines(cx: &Ctx) -> Vec<FastLine> {
    let fast = cx.fast_nets();
    let mut seen: BTreeSet<NetId> = fast.iter().map(|f| f.net).collect();
    let mut out = Vec::new();
    for f in fast.iter() {
        let driver = driver(cx, f.net).map(|d| cx.board().pin(d.pin).part);
        out.push(FastLine {
            fast: f.clone(),
            driver,
        });
        if f.role != Role::Clock || driver.is_none() {
            continue;
        }
        for edge in cx.conduction().edges_at(f.net) {
            let far = edge.far(f.net);
            let in_series = matches!(edge.element, Element::Short)
                || matches!(edge.element, Element::Resistor(Some(ohms)) if ohms <= MATCHING_OHMS_MAX);
            if in_series && !cx.power().is_power_net(far) && seen.insert(far) {
                let fast = FastNet {
                    net: far,
                    ..f.clone()
                };
                out.push(FastLine { fast, driver });
            }
        }
    }
    out
}

/// The longest branch of a net
struct Stub {
    net: NetId,
    fast: FastNet,
    at: Pt,
    /// nm
    length: f64,
    limit: f64,
    why: Limit,
    /// The pads on it that the signal has no business at, or the second load
    parts: BTreeSet<PartId>,
    /// It carries the signal to a part that needs it
    load: bool,
}

/// The way a net is for: from the pin that drives it to the farthest end, or the longest between two ends
fn main_way(cx: &Ctx, board: &BoardCopper, net: NetId) -> Option<Path> {
    let ends: Vec<PadId> = board
        .pads_of(net)
        .iter()
        .copied()
        .filter(|pad| stop(cx, board, net, *pad) == Stop::End)
        .collect();
    let from: Vec<PadId> = match driver(cx, net) {
        Some(driver) => pads(cx, board, driver.pin),
        None if ends.len() <= ENDS_MAX => ends.clone(),
        None => return None,
    };
    from.iter()
        .flat_map(|a| ends.iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| a != b)
        .filter_map(|(a, b)| board.path(net, a, b))
        .max_by(|a, b| a.length.total_cmp(&b.length))
        .filter(|path| !path.by_outline)
}

/// The longest branch a net may have, nm, and why
fn limit(cx: &Ctx, board: &BoardCopper, line: &FastLine, path: &Path) -> (f64, Limit) {
    let fast = &line.fast;
    let is_pair = fast.role == Role::Pair || cx.fast_nets().pair_of(fast.net).is_some();
    if is_pair {
        let gigabit = matches!(
            fast.link,
            Link::Usb3
                | Link::Pcie
                | Link::Sata
                | Link::Hdmi
                | Link::DisplayPort
                | Link::Sgmii
                | Link::Mipi
        );
        let datasheet = |doc: &str| Provenance::Datasheet { doc: doc.into() };
        if gigabit {
            return (GIGABIT_STUB_NM, Limit::Pair(datasheet(GIGABIT)));
        }
        let source = match cx.param_source(&META, "pair_stub") {
            Provenance::Derived { .. } => datasheet(USB2),
            stated => stated,
        };
        return (
            cx.param(&META, "pair_stub") * NM_PER_MM,
            Limit::Pair(source),
        );
    }
    let rise = rise(cx, &META, &[fast.net], line.driver);
    let ps_per_nm = board.delay_or_typical(path).ps / path.length;
    (
        rise.ps * RISE_SHARE / ps_per_nm,
        Limit::Edge {
            ps: rise.ps,
            stated: rise.stated,
            source: rise.source,
        },
    )
}

/// What a branch is for a fast net: the parts it leads to for nothing, or the second load at its end. `None` for one
/// that says nothing: it reaches a pour or a part that other checks place, it comes back to the way, or it starts at
/// the end of the way, where two lines share a pin.
fn branch(
    cx: &Ctx,
    board: &BoardCopper,
    fast: &FastNet,
    path: &Path,
    branch: &Branch,
) -> Option<(BTreeSet<PartId>, bool)> {
    let layout = board.layout();
    let half = |pad: PadId| {
        let size = layout.pad(pad).size;
        size.x.max(size.y) as f64 / 2.0
    };
    let at_end = branch.along <= half(path.from) || branch.along >= path.length - half(path.to);
    if branch.poured || branch.meets_again || at_end {
        return None;
    }
    let mut parts = BTreeSet::new();
    let mut loads = BTreeSet::new();
    for (pad, _) in &branch.pads {
        let part = layout.footprint(layout.pad(*pad).footprint).part?;
        match stop(cx, board, fast.net, *pad) {
            Stop::Hanging => parts.insert(part),
            Stop::End => loads.insert(part),
            Stop::Other => return None,
        };
    }
    if loads.is_empty() {
        return Some((parts, false));
    }
    // Every chip of a DDR bus hangs on a branch, and a bus reaches its chips as it can
    let counts = fast.role != Role::Data && fast.link != Link::Ddr;
    counts.then_some((loads, true))
}

/// The longest branch of a fast net that is above its limit, one for nothing before one to a load
fn judged(cx: &Ctx, board: &BoardCopper, line: &FastLine) -> Option<Stub> {
    let fast = &line.fast;
    let path = main_way(cx, board, fast.net)?;
    let (limit, why) = limit(cx, board, line, &path);
    let (found, (parts, load)) = board
        .branches(&path)
        .into_iter()
        .filter(|b| b.length > limit)
        .filter_map(|b| {
            let what = branch(cx, board, fast, &path, &b)?;
            Some((b, what))
        })
        .max_by(|(a, (_, a_load)), (b, (_, b_load))| {
            b_load.cmp(a_load).then(a.length.total_cmp(&b.length))
        })?;
    Some(Stub {
        net: fast.net,
        fast: fast.clone(),
        at: found.place,
        length: found.length,
        limit,
        why,
        parts,
        load,
    })
}

fn finding(cx: &Ctx, stubs: &[Stub]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let worst = stubs
        .iter()
        .max_by(|a, b| b.load.cmp(&a.load).then(a.length.total_cmp(&b.length)))?;
    let names: Vec<&str> = stubs.iter().map(|s| b.net(s.net).name.as_str()).collect();
    let fast = &worst.fast;
    let parts: Vec<String> = worst
        .parts
        .iter()
        .map(|p| {
            let name = &b.part(*p).designator;
            if cx.fitted(*p) {
                name.clone()
            } else {
                format!("{name}, which is not fitted")
            }
        })
        .collect();
    let leads = if parts.is_empty() {
        "to nothing".to_owned()
    } else {
        format!("to {}", and_list(&parts))
    };
    let of = if names.len() > 1 {
        format!(", the longest of {}", and_list(&names))
    } else {
        String::new()
    };
    let limit = shown(cx, worst.limit);
    let mut f = cx
        .finding(&META)
        .nets(stubs.iter().map(|s| s.net))
        .related_parts(stubs.iter().flat_map(|s| s.parts.iter().copied()))
        .message(format!(
            "a branch of {} leaves {} at {} and goes {leads}{of}; more than {limit} reflects the signal",
            shown(cx, worst.length),
            b.net(worst.net).name,
            cx.units().xy(worst.at.x, worst.at.y),
        ))
        .fact("fast", fast.reason(b), cx.fast_source(fast))
        .fact(
            "branch",
            shown(cx, worst.length),
            Provenance::Board {
                file: layout.file.clone(),
            },
        );
    let mut candidate = worst.load;
    f = match &worst.why {
        Limit::Pair(source) => f.fact("limit", limit, source.clone()),
        Limit::Edge { ps, stated, source } => {
            candidate |= !stated;
            f.fact("rise time", shown_time(*ps), source.clone()).fact(
                "limit",
                format!("{limit}, the way of 1/6 of the rise time"),
                Provenance::Derived {
                    rule: "Johnson, How Close is Close Enough?".into(),
                },
            )
        }
    };
    if candidate {
        f = f.candidate();
    }
    let fix = if worst.load {
        "run the line through the pads of one part to the next, or give each load a driver of its own"
    } else if parts.is_empty() {
        "remove the track that leads to nothing"
    } else {
        "route the line through the pad, or move the part to the line"
    };
    Some(f.fix(fix).build())
}

impl Check for Lay45 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each fast net the way from its driver to the farthest end, or the longest between two ends, and the longest
    /// branch off it that is above the limit. A branch to a test point, a part that is not fitted, a large resistor or
    /// nothing is a finding; one to a second load of a clock or a pair is a candidate, and so is one that only the
    /// assumed rise time makes too long. The two lines of a pair are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let fast = cx.fast_nets();
        let mut found: BTreeMap<NetId, Vec<Stub>> = BTreeMap::new();
        for stub in fast_lines(cx).iter().filter_map(|l| judged(cx, board, l)) {
            let subject = fast
                .pair_of(stub.net)
                .map_or(stub.net, |p| p.positive.min(p.negative));
            found.entry(subject).or_default().push(stub);
        }
        found
            .values()
            .filter_map(|stubs| finding(cx, stubs))
            .collect()
    }
}

inventory::submit!(Registered(&Lay45));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SCHEMATIC: &str = "lay-45_stubs";

    // A test point at the end of a branch of a pair and of a clock behind its series resistor, a part that is not fitted
    // on a clock with a fast edge, a clock with a second load on a long branch, one with a large resistor to another
    // signal there, and a track to nothing. Right: a pair through the pad of its test point, a short branch to one, a
    // branch of the same length on a clock with a slow edge, and /CLK_RING with a second way beside its line.
    #[test]
    fn branches_of_fast_nets() {
        let found = fingerprints(&super::Lay45, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-45:net /CLK_DEAD",
                "LAY-45:net /CLK_DNP",
                "LAY-45:net /CLK_PULL",
                "LAY-45:net /CLK_SER_R",
                "LAY-45:net /CLK_TWO",
                "LAY-45:net /REF_N|net /REF_P"
            ],
            "{found:?}"
        );
    }

    // The resistor is no second load, which would be a candidate
    #[test]
    fn a_large_resistor_is_no_load() {
        let report = report_with(&super::Lay45, SCHEMATIC, &with_project(SCHEMATIC));
        let mut found = report.findings.iter().map(|f| f.fingerprint_names());
        assert!(found.any(|f| f == "LAY-45:net /CLK_PULL"));
    }

    #[test]
    fn a_longer_branch_by_the_project() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set("LAY-45.pair_stub", 20.0).unwrap();
        let found = fingerprints_with(&super::Lay45, SCHEMATIC, &opts);
        assert!(!found.iter().any(|f| f.contains("REF")), "{found:?}");
    }
}
