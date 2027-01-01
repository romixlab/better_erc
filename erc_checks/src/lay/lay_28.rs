//! `LAY-28` Differential pair skewed, uncoupled or uneven

use crate::conn::protect::says;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::line::{Difference, Line, Way, pairs};
use erc_analysis::buses::MemberRole;
use erc_analysis::fast::Link;
use erc_model::layout::{BoardData, Pt};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeSet;

pub struct Lay28;

/// What a length on the board may be off by: a track that does not meet the middle of its pad, nm
pub(super) const SLACK_NM: f64 = 20_000.0;

/// The bit rate from which a USB 2.0 port has limits, bit/s
const HIGH_SPEED: f64 = 480e6;

/// The setting of the links that no document sets a limit for
const OTHER: &str = "other";

const SLLA414: &str = "TI SLLA414A, High-Speed Layout Guidelines, 2.4 DisplayPort";

pub(super) const fn in_mm(name: &'static str, default: f64, doc: &'static str) -> Param {
    Param {
        name,
        default,
        unit: "mm",
        doc,
        choices: &[],
    }
}

static META: CheckMeta = CheckMeta {
    id: "LAY-28",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Conduction,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
    ],
    overlaps: &[],
    params: &[
        in_mm(
            "usb2",
            1.27,
            "how much the two lines of a USB 2.0 high-speed pair may differ",
        ),
        in_mm(
            "usb3",
            0.127,
            "how much the two lines of a USB 3 pair may differ",
        ),
        in_mm(
            "pcie",
            0.127,
            "how much the two lines of a PCIe pair may differ",
        ),
        in_mm(
            "sata",
            0.127,
            "how much the two lines of a SATA pair may differ",
        ),
        in_mm(
            "hdmi",
            0.127,
            "how much the two lines of an HDMI pair may differ",
        ),
        in_mm(
            "displayport",
            0.127,
            "how much the two lines of a DisplayPort pair may differ",
        ),
        in_mm(
            "sgmii",
            0.127,
            "how much the two lines of an SGMII pair may differ",
        ),
        in_mm(
            "ddr",
            0.508,
            "how much the two lines of a DDR clock or strobe may differ",
        ),
        in_mm(
            OTHER,
            1.27,
            "how much the two lines of any other pair may differ before it is listed as a candidate",
        ),
        Param {
            name: "spread",
            default: 3.0,
            unit: "",
            doc: "how many times their usual distance the two lines are from each other where they count as apart",
            choices: &[],
        },
        in_mm(
            "apart",
            5.0,
            "how long the two lines may run apart in all before the pair is listed as a candidate",
        ),
        in_mm(
            "breakout",
            6.35,
            "how far from a part the two lines may run apart",
        ),
        in_mm(
            "uneven",
            1.0,
            "how much farther along one line than on the other a series part or a test point may be",
        ),
    ],
};

/// The setting with the limit of a link
fn setting(link: Link) -> &'static str {
    match link {
        Link::Usb2 => "usb2",
        Link::Usb3 => "usb3",
        Link::Pcie => "pcie",
        Link::Sata => "sata",
        Link::Hdmi => "hdmi",
        Link::DisplayPort => "displayport",
        Link::Sgmii => "sgmii",
        Link::Ddr => "ddr",
        _ => OTHER,
    }
}

/// The document that the default limit of a link is from
fn document(link: Link) -> Option<&'static str> {
    match link {
        Link::DisplayPort => Some(SLLA414),
        _ => link.limits().pair_skew.map(|limit| limit.source),
    }
}

/// The links whose guide asks for as many vias on one line of a pair as on the other (TI SPRAAR7J, 3.9; TI SLLA414A,
/// 4.9)
fn counts_vias(link: Link) -> bool {
    matches!(
        link,
        Link::Usb2
            | Link::Usb3
            | Link::Pcie
            | Link::Sata
            | Link::Hdmi
            | Link::DisplayPort
            | Link::Sgmii
    )
}

/// Whether the project gives the limit
pub(super) fn is_set(cx: &Ctx, meta: &CheckMeta, name: &str) -> bool {
    matches!(cx.param_source(meta, name), Provenance::ProjectFile { .. })
}

/// A length in the units of the run, to 0.01 mm
pub(super) fn length(cx: &Ctx, nm: f64) -> String {
    cx.units().len((nm / 1e4).round() as i64 * 10_000)
}

/// How long a way is, with its delay where the stackup gives it: `53.21 mm, 341 ps`
pub(super) fn size(cx: &Ctx, way: &Way) -> String {
    let ps = way.delay().map(|ps| format!(", {ps:.0} ps"));
    format!("{}{}", length(cx, way.whole()), ps.unwrap_or_default())
}

/// What two ways differ by: `3.2 mm (21 ps)`
pub(super) fn apart_by(cx: &Ctx, more: &Difference) -> String {
    let ps = more.delay.map(|ps| format!(" ({:.0} ps)", ps.abs()));
    let nm = more.nm().unwrap_or_default();
    format!("{}{}", length(cx, nm), ps.unwrap_or_default())
}

/// Whether a signal on these nets begins or ends at a part: one of the members of its interface, a transformer, and
/// where no interface is known any part that is no passive, no diode and no protection of the line
fn is_end(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    let class = cx.classes().get(part);
    if !cx.fitted(part) {
        return false;
    }
    let always = [
        PartClass::Transformer,
        PartClass::Mated,
        PartClass::Oscillator,
    ];
    if always.contains(&class) {
        return true;
    }
    let mut known = cx
        .interfaces()
        .interfaces
        .iter()
        .filter(|i| i.lines.iter().any(|l| nets.contains(&l.net)))
        .peekable();
    if known.peek().is_some() {
        return known
            .flat_map(|i| &i.members)
            .any(|m| m.part == part && m.role != MemberRole::TestPoint);
    }
    (class.is_ic() || class.is_connector())
        && (class != PartClass::Ic || !says(cx, part, &["esd", "tvs", "surge"]))
}

/// The parts that all these lines begin or end at, the one that the others talk to first
pub(super) fn ends(cx: &Ctx, lines: &[&Line]) -> Vec<PartId> {
    let nets: BTreeSet<NetId> = lines.iter().flat_map(|l| &l.nets).copied().collect();
    let Some((first, others)) = lines.split_first() else {
        return Vec::new();
    };
    let mut on_all = first.parts(cx.board());
    for line in others {
        let own = line.parts(cx.board());
        on_all.retain(|p| own.contains(p));
    }
    let mut out: Vec<PartId> = on_all
        .into_iter()
        .filter(|p| is_end(cx, *p, &nets))
        .collect();
    let controls = |part: PartId| {
        let interfaces = cx.interfaces().interfaces.iter();
        interfaces
            .filter(|i| i.lines.iter().any(|l| nets.contains(&l.net)))
            .flat_map(|i| &i.members)
            .any(|m| m.part == part && m.role == MemberRole::Controller)
    };
    out.sort_by_key(|p| !controls(*p));
    out
}

/// The bit rate of a USB 2.0 pair: the speed that the project states for one of its nets, else what the ICs at its
/// ends can do. `None` when one of them does not state it.
fn usb_rate(cx: &Ctx, nets: &BTreeSet<NetId>, ends: &[PartId]) -> Option<f64> {
    let stated = nets.iter().filter_map(|n| cx.project_net(*n)?.speed);
    if let Some(speed) = stated.reduce(f64::max) {
        return Some(speed);
    }
    let rate = |part: PartId| cx.part_data().get(part)?.data.figures.get("usb_rate")?.max;
    let ics = ends
        .iter()
        .filter(|p| !cx.classes().get(**p).is_connector());
    let rates: Option<Vec<f64>> = ics.map(|p| rate(*p)).collect();
    rates?.into_iter().reduce(f64::min)
}

/// A pair of lines between two parts
struct Pair<'a> {
    link: Link,
    lines: &'a [Line; 2],
    ends: [PartId; 2],
    ways: [Way; 2],
    /// Its limits are known to hold: a USB 2.0 pair may run too slowly for them
    sure: bool,
}

/// What is wrong with a pair, as part of a sentence
#[derive(Default)]
struct Faults {
    texts: Vec<String>,
    fixes: Vec<&'static str>,
    /// The test points that the texts name
    points: Vec<PartId>,
    /// One of them breaks a limit that a document or the project states
    broken: bool,
}

impl Pair<'_> {
    fn name(&self, cx: &Ctx, line: usize) -> String {
        let first = self.lines[line].nets[0];
        cx.board().net(first).name.clone()
    }

    fn difference(&self) -> Difference {
        self.ways[0].difference(&self.ways[1])
    }

    fn faults(&self, cx: &Ctx, board: &BoardCopper) -> Faults {
        let mut out = Faults::default();
        self.skewed(cx, &mut out);
        self.holes(cx, &mut out);
        self.runs_apart(cx, &mut out);
        self.uneven(cx, board, &mut out);
        out
    }

    fn skewed(&self, cx: &Ctx, out: &mut Faults) {
        let name = setting(self.link);
        let limit = cx.param(&META, name) * NM_PER_MM;
        let more = self.difference();
        if more.least_nm().is_none_or(|nm| nm <= limit + SLACK_NM) {
            return;
        }
        let known = name != OTHER || is_set(cx, &META, name);
        out.broken |= known && self.sure;
        let allowed = if known {
            format!(
                "more than the {} for {}",
                length(cx, limit),
                self.link.name()
            )
        } else {
            "without a known limit for this link".to_owned()
        };
        out.texts
            .push(format!("differ by {}, {allowed}", apart_by(cx, &more)));
        out.fixes
            .push("add length to the shorter line close to where the difference arises");
    }

    fn holes(&self, cx: &Ctx, out: &mut Faults) {
        let [a, b] = [0, 1].map(|i| self.ways[i].holes());
        if a == b {
            return;
        }
        out.broken |= counts_vias(self.link) && self.sure;
        let [p, n] = [0, 1].map(|i| self.name(cx, i));
        out.texts.push(format!(
            "change their layer {a} times on {p} and {b} on {n}"
        ));
        out.fixes.push("give both lines the same vias");
    }

    /// Both lines are looked at: a detour of one shows on itself, and hardly on the other
    fn runs_apart(&self, cx: &Ctx, out: &mut Faults) {
        let nm = |name: &str| cx.param(&META, name) * NM_PER_MM;
        let spread = cx.param(&META, "spread");
        let [a, b] = &self.ways;
        let sides = [(a, b), (b, a)];
        let found = sides.map(|(own, other)| stretches_apart(own, other, spread, nm("breakout")));
        let longest = found
            .into_iter()
            .flatten()
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((far, at)) = longest.filter(|(far, _)| *far > nm("apart")) {
            out.texts.push(format!(
                "run apart for {} from {} on",
                length(cx, far),
                cx.units().xy(at.x, at.y)
            ));
            out.fixes
                .push("keep the two lines side by side, around parts too");
        }
    }

    fn uneven(&self, cx: &Ctx, board: &BoardCopper, out: &mut Faults) {
        let most = cx.param(&META, "uneven") * NM_PER_MM + SLACK_NM;
        let name = |part: PartId| cx.board().part(part).designator.clone();
        // The parts in series in their order: each ends one path and begins the next
        let starts = [0, 1].map(|i| self.ways[i].starts());
        let joints = self.ways[0].joints.iter().zip(&self.ways[1].joints);
        for (i, (a, b)) in joints.enumerate() {
            let (Some(x), Some(y)) = (starts[0].get(i + 1), starts[1].get(i + 1)) else {
                continue;
            };
            let off = (x - y).abs();
            if a != b && off > most {
                out.texts.push(format!(
                    "have {} and {} {} apart along the way",
                    name(*a),
                    name(*b),
                    length(cx, off)
                ));
                out.fixes.push("place the series parts side by side");
            }
        }
        let points = [0, 1].map(|i| test_points(cx, board, &self.ways[i]));
        for (own, other) in [(0, 1), (1, 0)] {
            let lone = |(_, at): &&(PartId, f64)| {
                let mut theirs = points[other].iter();
                !theirs.any(|(_, there)| (there - at).abs() <= most)
            };
            let lone: Vec<PartId> = points[own].iter().filter(lone).map(|p| p.0).collect();
            if !lone.is_empty() {
                let names: Vec<String> = lone.iter().map(|p| name(*p)).collect();
                out.texts.push(format!(
                    "have {} on {} alone at its place",
                    names.join(" and "),
                    self.name(cx, own)
                ));
                out.fixes
                    .push("take the test points off, or place one on each line side by side");
                out.points.extend(lone);
            }
        }
        out.fixes.dedup();
    }

    fn finding(&self, cx: &Ctx, faults: &Faults) -> Option<Finding> {
        let [from, to] = self.ends.map(|p| cx.board().part(p).designator.as_str());
        let [p, n] = [0, 1].map(|i| self.name(cx, i));
        let source = Provenance::Board {
            file: cx.board().layout.as_ref()?.file.clone(),
        };
        let nets = self.lines.iter().flat_map(|l| &l.nets).copied();
        let joints = self.lines.iter().flat_map(|l| &l.joints).map(|j| j.part);
        let name = setting(self.link);
        let limit = length(cx, cx.param(&META, name) * NM_PER_MM);
        let mut out = cx
            .finding(&META)
            .nets(nets)
            .related_parts(self.ends)
            .related_parts(joints)
            .related_parts(faults.points.iter().copied())
            .message(format!(
                "{p} and {n} {} ({from} to {to})",
                faults.texts.join("; they ")
            ))
            .fact(p, size(cx, &self.ways[0]), source.clone())
            .fact(n, size(cx, &self.ways[1]), source.clone());
        let parts = self.sections(cx);
        if parts.len() > 1 {
            let first = self.name(cx, 0);
            out = out.fact(format!("{first} longer by"), parts.join(", "), source);
        }
        let from_document = document(self.link).filter(|_| !is_set(cx, &META, name));
        out = match from_document {
            Some(doc) => out.fact("limit", limit, Provenance::Datasheet { doc: doc.into() }),
            None => out.fact("limit", limit, cx.param_source(&META, name)),
        };
        if let Some(fast) = cx.fast_nets().get(self.lines[0].nets[0]) {
            out = out.fact("fast", fast.reason(cx.board()), cx.fast_source(fast));
        }
        if !self.sure {
            out = out.fact(
                "rate",
                "not known, and the limits are those of high speed",
                Provenance::Derived {
                    rule: "no speed in the project file, no usb_rate in the part data".into(),
                },
            );
        }
        out = out.fix(faults.fixes.join("; "));
        Some(if faults.broken { out } else { out.candidate() }.build())
    }

    /// How much longer the first line is than the other on each net between two parts: `-0.1 mm to L1`
    fn sections(&self, cx: &Ctx) -> Vec<String> {
        let [a, b] = &self.ways;
        if a.paths.len() != b.paths.len() {
            return Vec::new();
        }
        let whole = |way: &Way, i: usize| {
            let path = &way.paths[i];
            path.length + path.height().unwrap_or(0.0)
        };
        let to = |i: usize| a.joints.get(i).copied().unwrap_or(self.ends[1]);
        (0..a.paths.len())
            .map(|i| {
                let more = whole(a, i) - whole(b, i);
                let part = &cx.board().part(to(i)).designator;
                format!("{} to {part}", length(cx, more))
            })
            .collect()
    }
}

/// How long a way runs in all at more than `spread` times the usual distance from the other one, nm, and where that
/// begins; what is within `breakout` of a part in the line is left out
fn stretches_apart(own: &Way, other: &Way, spread: f64, breakout: f64) -> Option<(f64, Pt)> {
    let places = own.apart(other);
    let mut near: Vec<f64> = places
        .iter()
        .map(|p| p.off)
        .filter(|off| off.is_finite())
        .collect();
    near.sort_by(f64::total_cmp);
    let (least, median) = (*near.first()?, *near.get(near.len() / 2)?);
    // Two lines that are apart most of the way have no usual distance but the one they start at
    let usual = if median > spread * least {
        least
    } else {
        median
    };
    let end: f64 = own.paths.iter().map(|p| p.length).sum();
    let mut parts = own.starts();
    parts.push(end);
    let counts = |along: f64, off: f64| {
        off > spread * usual && parts.iter().all(|at| (at - along).abs() > breakout)
    };
    let mut out: Option<(f64, Pt)> = None;
    for two in places.windows(2) {
        let [a, b] = two else { continue };
        if counts(a.along, a.off) && counts(b.along, b.off) {
            let (so_far, at) = out.unwrap_or((0.0, a.at));
            out = Some((so_far + b.along - a.along, at));
        }
    }
    out
}

/// The test points on a way, each with its distance from the start, nm
fn test_points(cx: &Ctx, board: &BoardCopper, way: &Way) -> Vec<(PartId, f64)> {
    let mut out = Vec::new();
    for (path, start) in way.paths.iter().zip(way.starts()) {
        for met in board.order(path) {
            let pad = board.layout().pad(met.pad);
            let part = board.layout().footprint(pad.footprint).part;
            let point = part.filter(|p| cx.classes().get(*p) == PartClass::TestPoint);
            out.extend(point.map(|p| (p, start + met.along)));
        }
    }
    out
}

/// A way on which copper pours leave the length open is left out, with a note
pub(super) fn leave_out(cx: &Ctx, meta: &CheckMeta, line: &Line, way: Way) -> Option<Way> {
    if !way.vague {
        return Some(way);
    }
    let name = &cx.board().net(line.nets[0]).name;
    cx.note(format!(
        "{} leaves out the line {name}: a pour is part of its way, so its length is not known",
        meta.id
    ));
    None
}

impl Check for Lay28 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each pair, with its nets on both sides of the parts in series, the ways of its two lines from the part that
    /// drives it to each other one. One finding for a pair, with all that is wrong, at the part where the two lines
    /// differ most.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let fast = &cx.fast_nets().pairs;
        let nets: Vec<[NetId; 2]> = fast.iter().map(|p| [p.positive, p.negative]).collect();
        let mut out = Vec::new();
        for lines in pairs(cx.conduction(), &nets) {
            let Some(link) = cx.fast_nets().pair_of(lines[0].nets[0]).map(|p| p.link) else {
                continue;
            };
            let ends = ends(cx, &[&lines[0], &lines[1]]);
            let Some((from, others)) = ends.split_first() else {
                continue;
            };
            let mut sure = true;
            if link == Link::Usb2 {
                let nets = lines.iter().flat_map(|l| &l.nets).copied().collect();
                match usb_rate(cx, &nets, &ends) {
                    Some(rate) if rate < HIGH_SPEED => continue,
                    rate => sure = rate.is_some(),
                }
            }
            let mut worst: Option<(Pair, Faults)> = None;
            for to in others {
                let way = |line: &Line| {
                    let way = board.way(&line.hops(cx.board(), board, *from, *to)?)?;
                    leave_out(cx, &META, line, way)
                };
                let (Some(a), Some(b)) = (way(&lines[0]), way(&lines[1])) else {
                    continue;
                };
                let pair = Pair {
                    link,
                    lines: &lines,
                    ends: [*from, *to],
                    ways: [a, b],
                    sure,
                };
                let faults = pair.faults(cx, board);
                let key = |pair: &Pair, faults: &Faults| {
                    let nm = pair.difference().least_nm().unwrap_or(0.0);
                    (faults.broken, nm)
                };
                let is_worse = worst
                    .as_ref()
                    .is_none_or(|(p, f)| key(&pair, &faults) > key(p, f));
                if !faults.texts.is_empty() && is_worse {
                    worst = Some((pair, faults));
                }
            }
            out.extend(worst.and_then(|(pair, faults)| pair.finding(cx, &faults)));
        }
        out
    }
}

inventory::submit!(Registered(&Lay28));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, report_with, with_project};

    /// nm in a thousandth of an inch, the unit of the layout guides
    const MIL: f64 = 25_400.0;

    const SHEET: &str = "lay-28_pair_lengths";

    // TMDS_D0 is 4 mm longer on one line, TMDS_D1 has vias on one line only, the two lines of TMDS_D2 run apart.
    // USB_HOST is 3 mm longer on one line, and so is USB_AUX, whose rate is not known. The capacitors of SSTX are out
    // of step. TMDS_CLK is right, and so is SSRX, whose longer line is as much shorter inside the package, and
    // USB_SLOW at 12 Mbit/s.
    #[test]
    fn pairs_of_unequal_lines() {
        let wanted = [
            "LAY-28:net /SSTX_C_N|net /SSTX_C_P|net /SSTX_N|net /SSTX_P",
            "LAY-28:net /TMDS_D0_N|net /TMDS_D0_P",
            "LAY-28:net /TMDS_D1_N|net /TMDS_D1_P",
            "LAY-28:net /TMDS_D2_N|net /TMDS_D2_P",
            "LAY-28:net /USB_AUX_DM|net /USB_AUX_DP",
            "LAY-28:net /USB_HOST_DM|net /USB_HOST_DP",
        ];
        assert_eq!(fingerprints(&Lay28, SHEET), wanted);
    }

    // Only what breaks a limit of a document is a warning, the rest is for a person to judge
    #[test]
    fn what_no_document_limits_is_a_candidate() {
        let report = report_with(&Lay28, SHEET, &with_project(SHEET));
        let mut sure: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        sure.sort_unstable();
        let wanted = [
            "LAY-28:net /TMDS_D0_N|net /TMDS_D0_P",
            "LAY-28:net /TMDS_D1_N|net /TMDS_D1_P",
            "LAY-28:net /USB_HOST_DM|net /USB_HOST_DP",
        ];
        assert_eq!(sure, wanted);
    }

    // An editor points at the test point that the message names
    #[test]
    fn a_lone_test_point_is_related() {
        let report = report_with(&Lay28, SHEET, &with_project(SHEET));
        let aux = "LAY-28:net /USB_AUX_DM|net /USB_AUX_DP";
        let finding = report
            .candidates
            .iter()
            .find(|f| f.fingerprint_names() == aux)
            .expect("the pair with the test point is a candidate");
        assert!(finding.message.contains("TP1"), "{}", finding.message);
        let related: Vec<String> = finding.related.iter().map(|s| s.to_string()).collect();
        assert!(related.contains(&"part TP1".to_owned()), "{related:?}");
    }

    // The defaults are the limits that the analysis knows with their documents
    #[test]
    fn the_settings_are_the_limits_of_the_documents() {
        for link in [
            Link::Usb2,
            Link::Usb3,
            Link::Pcie,
            Link::Sata,
            Link::Hdmi,
            Link::Sgmii,
            Link::Ddr,
        ] {
            let limit = link.limits().pair_skew.expect("the link has a limit");
            let own = META.param(setting(link)).expect("the link has a setting");
            assert!(
                (own.default * NM_PER_MM - limit.value).abs() < 1.0,
                "{link:?}"
            );
        }
        let displayport = META.param("displayport").expect("a setting");
        assert!((displayport.default * NM_PER_MM - 5.0 * MIL).abs() < 1.0);
    }
}
