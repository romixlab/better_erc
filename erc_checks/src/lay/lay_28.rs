//! `LAY-28` Differential pair skewed, uncoupled or uneven

use crate::conn::protect::says;
use crate::hs::usb_names::named_rate;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::line::{Difference, Line, Way, pairs};
use erc_analysis::buses::MemberRole;
use erc_analysis::fast::{Limit, Link, Role};
use erc_model::layout::{BoardData, Pt};
use erc_model::{EcadPinType, NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay28;

/// What a length on the board may be off by: a track that does not meet the middle of its pad, nm
pub(super) const SLACK_NM: f64 = 20_000.0;

/// The bit rate from which a USB 2.0 port has limits, bit/s
pub(super) const HIGH_SPEED: f64 = 480e6;

/// The setting of the links that no document sets a limit for
const OTHER: &str = "other";

const SLLA414: &str = "TI SLLA414A, High-Speed Layout Guidelines, 2.4 DisplayPort";
const USB20: &str = "USB 2.0 specification, 7.1.3 Cable Skew and table 7-12, TSKEW";
const SATA30: &str = "Serial ATA Revision 3.0, table 31, TX Differential Skew";
const HDMI: &str = "HDMI limit for a source, 0.15 bit times, as in TI TMDS181, switching characteristics, tSK_INTRA";
const HDMI_IN: &str = "TI TMDS181, switching characteristics, tRX_INTRA, for an HDMI input";
const DP: &str =
    "DisplayPort limit, as in the TI DisplayPort Design Guide, April 2009, on intra-pair skew";
const SGMII: &str = "TI SNLS663A, DP83TC814R-Q1, layout guidelines, SGMII";

/// The most that an HDMI source may put between the two lines of a pair, in bit times
const HDMI_BITS: f64 = 0.15;

/// The top bit rate of a TMDS pair of HDMI 2.0, bit/s
const HDMI_TOP: f64 = 6e9;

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
            "how much the two lines of a USB 2.0 high-speed pair may differ by the layout guide",
        ),
        in_mm(
            "usb3",
            0.127,
            "how much the two lines of a USB 3 pair may differ by the layout guide",
        ),
        in_mm(
            "pcie",
            0.127,
            "how much the two lines of a PCIe pair may differ by the layout guide",
        ),
        in_mm(
            "sata",
            0.127,
            "how much the two lines of a SATA pair may differ by the layout guide",
        ),
        in_mm(
            "hdmi",
            0.127,
            "how much the two lines of an HDMI pair may differ by the layout guide",
        ),
        in_mm(
            "displayport",
            0.127,
            "how much the two lines of a DisplayPort pair may differ by the layout guide",
        ),
        in_mm(
            "sgmii",
            0.127,
            "how much the two lines of an SGMII pair may differ by the layout guide",
        ),
        in_mm(
            "ddr",
            0.508,
            "how much the two lines of a DDR clock or strobe may differ by the layout guide",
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

/// The skew that the standard of a link allows, or the maker of its parts, ps. `None` where no document at hand states
/// one: PCIe, USB 3 and DDR have only the lengths of layout guides. An HDMI input takes more than a source may give.
fn standard(link: Link, rate: Option<f64>, is_input: bool) -> Option<Limit> {
    let (value, source) = match link {
        // What the cable alone may add
        Link::Usb2 => (100.0, USB20),
        Link::Sata => (20.0, SATA30),
        Link::Hdmi if is_input => (112.0, HDMI_IN),
        Link::Hdmi => (HDMI_BITS * 1e12 / rate.unwrap_or(HDMI_TOP), HDMI),
        Link::DisplayPort => (20.0, DP),
        Link::Sgmii => (20.0, SGMII),
        _ => return None,
    };
    Some(Limit { value, source })
}

/// Whether the limit of [`standard`] rests on a bit rate that nothing states
fn is_assumed(link: Link, rate: Option<f64>, is_input: bool) -> bool {
    link == Link::Hdmi && rate.is_none() && !is_input
}

/// How sure and how bad a fault is
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Level {
    /// No document limits it, or nothing tells that the limit holds here: for a person to judge
    #[default]
    Candidate,
    /// Past what a layout guide asks for, within what the link stands: a suggestion
    Guide,
    /// Past the limit of the standard, or past the one that the project sets
    Limit,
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
/// ends can do, else what its names tell. `None` when none of them tells it.
pub(super) fn usb_rate(cx: &Ctx, nets: &BTreeSet<NetId>, ends: &[PartId]) -> Option<f64> {
    let stated = nets.iter().filter_map(|n| cx.project_net(*n)?.speed);
    if let Some(speed) = stated.reduce(f64::max) {
        return Some(speed);
    }
    let rate = |part: PartId| cx.part_data().get(part)?.data.figures.get("usb_rate")?.max;
    let ics = ends
        .iter()
        .filter(|p| !cx.classes().get(**p).is_connector());
    let rates: Option<Vec<f64>> = ics.map(|p| rate(*p)).collect();
    let slowest = rates.and_then(|r| r.into_iter().reduce(f64::min));
    slowest.or_else(|| named_rate(cx, nets))
}

/// The nets of the USB 2.0 pairs that are known to run slower than high speed, on both sides of the parts in series:
/// their edges take 4 ns and more, so the planes beside them matter little. A pair of unknown rate is none of them.
pub(super) fn slow_usb(cx: &Ctx) -> BTreeSet<NetId> {
    let fast = cx.fast_nets();
    let nets: Vec<[NetId; 2]> = fast
        .pairs
        .iter()
        .map(|p| [p.positive, p.negative])
        .collect();
    let is_usb = |net: &NetId| fast.pair_of(*net).is_some_and(|p| p.link == Link::Usb2);
    let mut out = BTreeSet::new();
    for lines in pairs(cx.conduction(), &nets) {
        let own: BTreeSet<NetId> = lines.iter().flat_map(|l| &l.nets).copied().collect();
        if !own.iter().any(is_usb) {
            continue;
        }
        let ends = ends(cx, &[&lines[0], &lines[1]]);
        if usb_rate(cx, &own, &ends).is_some_and(|rate| rate < HIGH_SPEED) {
            out.extend(own);
        }
    }
    out
}

/// A pair of lines between two parts
struct Pair<'a> {
    link: Link,
    lines: &'a [Line; 2],
    ends: [PartId; 2],
    ways: [Way; 2],
    /// Its limits are known to hold: a USB 2.0 pair may run too slowly for them
    sure: bool,
    /// What its standard allows, ps
    standard: Option<Limit>,
    /// That is for the top bit rate of the link, as none is stated
    assumed: bool,
}

/// The two lines of a pair, and the parts they begin or end at
type Member<'a> = (&'a [Line; 2], Vec<PartId>);

/// What the pairs of one finding share
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Port {
    /// The interface of the board they are lines of, by index
    Interface(usize),
    /// The parts they go between, where no interface knows them
    Ends(BTreeSet<PartId>),
    /// A clock or a pair that nothing tells more of stands for itself
    Alone(NetId),
}

impl Port {
    fn of(cx: &Ctx, link: Link, lines: &[Line; 2], ends: &[PartId]) -> Port {
        let first = lines[0].nets[0];
        if matches!(link, Link::Clock | Link::Other) {
            return Port::Alone(first);
        }
        let mut all = cx.interfaces().interfaces.iter();
        all.position(|i| i.lines.iter().any(|l| lines[0].nets.contains(&l.net)))
            .map_or_else(
                || Port::Ends(ends.iter().copied().collect()),
                Port::Interface,
            )
    }
}

/// Whether an IC at one of these ends takes the signal of a pair in. The other pairs of a port may run the other way.
fn is_input(cx: &Ctx, lines: &[Line; 2], ends: [PartId; 2]) -> bool {
    let board = cx.board();
    let nets = lines.iter().flat_map(|l| &l.nets);
    let mut pins = nets.flat_map(|n| &board.net(*n).pins);
    pins.any(|pin| {
        let pin = board.pin(*pin);
        ends.contains(&pin.part)
            && pin.etype.get() == Some(&EcadPinType::Input)
            && cx.classes().get(pin.part).is_ic()
    })
}

/// The highest bit rate that the project states for the data pairs among these nets, bit/s
fn stated_rate(cx: &Ctx, nets: &[NetId]) -> Option<f64> {
    let is_clock = |net: NetId| {
        let fast = cx.fast_nets().get(net);
        fast.is_some_and(|f| f.role == Role::Clock)
    };
    nets.iter()
        .filter(|n| !is_clock(**n))
        .filter_map(|n| cx.project_net(*n)?.speed)
        .reduce(f64::max)
}

/// How far two places on two ways are from each other along them, nm: as both count from the start, or by what lies
/// side by side on the board, so that a difference in length before them does not count
fn offset(own: &Way, other: &Way, at: f64, there: f64) -> f64 {
    let along = (at - there).abs();
    own.beside(at, other)
        .map_or(along, |beside| along.min((beside - there).abs()))
}

/// What is wrong with a pair, as part of a sentence
#[derive(Default)]
struct Faults {
    texts: Vec<String>,
    fixes: Vec<&'static str>,
    /// The test points that the texts name
    points: Vec<PartId>,
    /// The worst of them
    level: Level,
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

    /// Nothing is sure of a pair whose rate is not known
    fn raise(&self, out: &mut Faults, level: Level) {
        if self.sure {
            out.level = out.level.max(level);
        }
    }

    fn skewed(&self, cx: &Ctx, out: &mut Faults) {
        let name = setting(self.link);
        let limit = cx.param(&META, name) * NM_PER_MM;
        let more = self.difference();
        if more.least_nm().is_none_or(|nm| nm <= limit + SLACK_NM) {
            return;
        }
        let set = is_set(cx, &META, name);
        let past = self
            .standard
            .filter(|s| !set && more.least_ps().is_some_and(|ps| ps > s.value));
        let link = self.link.name();
        let (level, allowed) = if set {
            (
                Level::Limit,
                format!("more than the {} for {link}", length(cx, limit)),
            )
        } else if let Some(standard) = past {
            let text = format!("more than the {:.0} ps for {link}", standard.value);
            if self.assumed {
                (Level::Guide, format!("{text} at its top rate"))
            } else {
                (Level::Limit, text)
            }
        } else if name == OTHER {
            (
                Level::Candidate,
                "without a known limit for this link".to_owned(),
            )
        } else {
            let text = format!(
                "more than the {} of the layout guide for {link}",
                length(cx, limit)
            );
            (Level::Guide, text)
        };
        self.raise(out, level);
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
        if counts_vias(self.link) {
            self.raise(out, Level::Guide);
        }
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
                "run apart for {} in all, first at {}",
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
            let off = offset(&self.ways[0], &self.ways[1], *x, *y);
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
                !theirs.any(|(_, there)| {
                    offset(&self.ways[own], &self.ways[other], *at, *there) <= most
                })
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

/// One finding for the pairs of a port that are not right, the worst one first
fn finding(cx: &Ctx, port: &[(Pair, Faults)]) -> Option<Finding> {
    let ((worst, faults), others) = port.split_first()?;
    let [from, to] = worst.ends.map(|p| cx.board().part(p).designator.as_str());
    let [p, n] = [0, 1].map(|i| worst.name(cx, i));
    let source = Provenance::Board {
        file: cx.board().layout.as_ref()?.file.clone(),
    };
    let lines = || port.iter().flat_map(|(pair, _)| pair.lines);
    let link = worst.link.name();
    let among = if others.is_empty() {
        String::new()
    } else {
        format!(", the worst of {} uneven pairs of {link}", port.len())
    };
    let mut out = cx
        .finding(&META)
        .nets(lines().flat_map(|l| &l.nets).copied())
        .related_parts(port.iter().flat_map(|(pair, _)| pair.ends))
        .related_parts(lines().flat_map(|l| &l.joints).map(|j| j.part))
        .related_parts(port.iter().flat_map(|(_, f)| &f.points).copied())
        .message(format!(
            "{p} and {n} {} ({from} to {to}){among}",
            faults.texts.join("; they ")
        ))
        .fact(p.as_str(), size(cx, &worst.ways[0]), source.clone())
        .fact(n, size(cx, &worst.ways[1]), source.clone());
    let parts = worst.sections(cx);
    if parts.len() > 1 {
        out = out.fact(format!("{p} longer by"), parts.join(", "), source.clone());
    }
    for (pair, faults) in others {
        let [p, n] = [0, 1].map(|i| pair.name(cx, i));
        out = out.fact(
            format!("{p} and {n}"),
            faults.texts.join("; they "),
            source.clone(),
        );
    }
    let name = setting(worst.link);
    let set = is_set(cx, &META, name);
    let limit = length(cx, cx.param(&META, name) * NM_PER_MM);
    out = match document(worst.link).filter(|_| !set) {
        Some(doc) => out.fact(
            "layout guide",
            limit,
            Provenance::Datasheet { doc: doc.into() },
        ),
        None => out.fact("limit", limit, cx.param_source(&META, name)),
    };
    if let Some(standard) = worst.standard.filter(|_| !set) {
        let doc = standard.source.into();
        let allowed = format!("{:.0} ps", standard.value);
        out = out.fact("limit", allowed, Provenance::Datasheet { doc });
    }
    if worst.assumed && !set {
        out = out.fact(
            "rate",
            format!("not known, counts as {:.0} Gbit/s", HDMI_TOP / 1e9),
            Provenance::Derived {
                rule: "no speed in the project file, so the top rate of HDMI 2.0".into(),
            },
        );
    }
    if let Some(fast) = cx.fast_nets().get(worst.lines[0].nets[0]) {
        out = out.fact("fast", fast.reason(cx.board()), cx.fast_source(fast));
    }
    if !worst.sure {
        out = out.fact(
            "rate",
            "not known, and the limits are those of high speed",
            Provenance::Derived {
                rule: "no speed in the project file, no usb_rate in the part data".into(),
            },
        );
    }
    let mut fixes: Vec<&str> = Vec::new();
    for fix in port.iter().flat_map(|(_, f)| &f.fixes) {
        if !fixes.contains(fix) {
            fixes.push(fix);
        }
    }
    out = out.fix(fixes.join("; "));
    let out = match faults.level {
        Level::Limit => out,
        Level::Guide => out.severity(Severity::Suggestion),
        Level::Candidate => out.candidate(),
    };
    Some(out.build())
}

/// How long a way runs in all at more than `spread` times the usual distance from the other one, nm, and where that
/// begins; what is within `breakout` of a part in the line is left out. Where no layer has both, all of it is apart.
fn stretches_apart(own: &Way, other: &Way, spread: f64, breakout: f64) -> Option<(f64, Pt)> {
    let places = own.apart(other);
    let mut near: Vec<f64> = places
        .iter()
        .map(|p| p.off)
        .filter(|off| off.is_finite())
        .collect();
    near.sort_by(f64::total_cmp);
    let middle = near.get(near.len() / 2);
    let (least, median) = near
        .first()
        .zip(middle)
        .map_or((0.0, 0.0), |(a, b)| (*a, *b));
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
    /// drives it to each other one, and all that is wrong at the part where the two lines differ most. One finding for
    /// the pairs of a port.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let fast = &cx.fast_nets().pairs;
        let nets: Vec<[NetId; 2]> = fast.iter().map(|p| [p.positive, p.negative]).collect();
        let all = pairs(cx.conduction(), &nets);
        let mut ports: BTreeMap<(Link, Port), Vec<Member>> = BTreeMap::new();
        for lines in &all {
            let Some(link) = cx.fast_nets().pair_of(lines[0].nets[0]).map(|p| p.link) else {
                continue;
            };
            let ends = ends(cx, &[&lines[0], &lines[1]]);
            let port = Port::of(cx, link, lines, &ends);
            ports.entry((link, port)).or_default().push((lines, ends));
        }
        let mut out = Vec::new();
        for ((link, _), members) in ports {
            let nets: Vec<NetId> = members
                .iter()
                .flat_map(|(lines, _)| lines.iter())
                .flat_map(|l| &l.nets)
                .copied()
                .collect();
            let rate = stated_rate(cx, &nets);
            let mut found: Vec<(Pair, Faults)> = members
                .into_iter()
                .filter_map(|(lines, ends)| worst_way(cx, board, link, lines, &ends, rate))
                .collect();
            found.sort_by(|(a, x), (b, y)| {
                let nm = |pair: &Pair| pair.difference().least_nm().unwrap_or(0.0);
                y.level.cmp(&x.level).then(nm(b).total_cmp(&nm(a)))
            });
            out.extend(finding(cx, &found));
        }
        out
    }
}

/// What is wrong with a pair between the part that drives it and the one where its two lines differ most; `None` where
/// nothing is
fn worst_way<'a>(
    cx: &Ctx,
    board: &BoardCopper,
    link: Link,
    lines: &'a [Line; 2],
    ends: &[PartId],
    rate: Option<f64>,
) -> Option<(Pair<'a>, Faults)> {
    let (from, others) = ends.split_first()?;
    let mut sure = true;
    if link == Link::Usb2 {
        let nets = lines.iter().flat_map(|l| &l.nets).copied().collect();
        match usb_rate(cx, &nets, ends) {
            Some(rate) if rate < HIGH_SPEED => return None,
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
        let input = is_input(cx, lines, [*from, *to]);
        let pair = Pair {
            link,
            lines,
            ends: [*from, *to],
            ways: [a, b],
            sure,
            standard: standard(link, rate, input),
            assumed: is_assumed(link, rate, input),
        };
        let faults = pair.faults(cx, board);
        let key = |pair: &Pair, faults: &Faults| {
            let nm = pair.difference().least_nm().unwrap_or(0.0);
            (faults.level, nm)
        };
        let is_worse = worst
            .as_ref()
            .is_none_or(|(p, f)| key(&pair, &faults) > key(p, f));
        if !faults.texts.is_empty() && is_worse {
            worst = Some((pair, faults));
        }
    }
    worst
}

inventory::submit!(Registered(&Lay28));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lay::{lay_26::Lay26, lay_27::Lay27, lay_41::Lay41};
    use crate::project_file::ProjectFile;
    use crate::testing::{report_with, with_project};
    use erc_model::layout::{Covers, LayerSet, Layout, Track, Via, ViaCover, Zone, ZoneFill};
    use erc_model::pt_mm;

    /// nm in a thousandth of an inch, the unit of the layout guides
    const MIL: f64 = 25_400.0;

    const SHEET: &str = "lay-28_pair_lengths";

    const HDMI: &str = "LAY-28:net /TMDS_D0_N|net /TMDS_D0_P|net /TMDS_D1_N|net /TMDS_D1_P|net /TMDS_D2_N|\
                        net /TMDS_D2_P";
    const HOST: &str = "LAY-28:net /USB_HOST_DM|net /USB_HOST_DP";
    const RETIMER: &str =
        "LAY-28:net /RT_TMDS_D0_N|net /RT_TMDS_D0_P|net /RT_TMDS_D1_N|net /RT_TMDS_D1_P";
    const LINK: &str = "LAY-28:net /USB_LINK_DM|net /USB_LINK_DP";

    /// The findings on the test board with this project file over its own, each with its severity, a candidate without
    fn levels(project: &str) -> Vec<(String, Option<Severity>)> {
        let mut opts = with_project(SHEET);
        let file = ProjectFile::parse("t.berc.toml", project).expect("a project file");
        opts.config.overlay(&file.config);
        let report = report_with(&Lay28, SHEET, &opts);
        let sure = report.findings.iter().map(|f| (f, Some(f.severity())));
        let all = sure.chain(report.candidates.iter().map(|f| (f, None)));
        let mut out: Vec<(String, Option<Severity>)> = all
            .map(|(f, severity)| (f.fingerprint_names().to_owned(), severity))
            .collect();
        out.sort();
        out
    }

    fn level(project: &str, names: &str) -> Option<Severity> {
        let all = levels(project);
        let own = all.into_iter().find(|(name, _)| name == names);
        own.expect("the board has the finding").1
    }

    // TMDS_D0 is 5 mm longer on one line, TMDS_D1 has vias on one line only, the two lines of TMDS_D2 run apart: one
    // finding for the port. USB_HOST is 3 mm longer on one line, and so is USB_AUX, whose rate is not known. The
    // capacitors of SSTX are out of step. TMDS_CLK is right, and so is SSRX, whose longer line is as much shorter
    // inside the package, and USB_SLOW at 12 Mbit/s. RT_TMDS_D0 goes into its chip and is 10 mm longer on one line,
    // RT_TMDS_D1 comes out of it and is 6 mm longer. The two lines of USB_LINK run on different layers.
    #[test]
    fn a_standard_warns_and_a_guide_suggests() {
        let wanted = [
            (RETIMER, Some(Severity::Suggestion)),
            (
                "LAY-28:net /SSTX_C_N|net /SSTX_C_P|net /SSTX_N|net /SSTX_P",
                None,
            ),
            (HDMI, Some(Severity::Suggestion)),
            ("LAY-28:net /USB_AUX_DM|net /USB_AUX_DP", None),
            (HOST, Some(Severity::Suggestion)),
            (LINK, None),
        ];
        let wanted = wanted.map(|(names, severity)| (names.to_owned(), severity));
        assert_eq!(levels(""), wanted);
    }

    // 5 mm are 29 ps: more than 0.15 bit times at 6 Gbit/s, less than that at 1.485 Gbit/s
    #[test]
    fn a_stated_rate_sets_the_limit_of_hdmi() {
        let slow = "[nets.\"/TMDS_D0_P\"]\nspeed = \"1485M\"\n";
        assert_eq!(level(slow, HDMI), Some(Severity::Suggestion));
        let fast = "[nets.\"/TMDS_D0_P\"]\nspeed = \"6000M\"\n";
        assert_eq!(level(fast, HDMI), Some(Severity::Warning));
    }

    // The 10 mm of RT_TMDS_D0 are 59 ps, which an input stands. The 6 mm of RT_TMDS_D1 are 35 ps, too much for an
    // output at 6 Gbit/s, though the other pair of the port goes into the chip.
    #[test]
    fn each_pair_has_the_limit_of_its_direction() {
        let fast = "[nets.\"/RT_TMDS_D1_P\"]\nspeed = \"6000M\"\n";
        assert_eq!(level(fast, RETIMER), Some(Severity::Warning));
    }

    /// What the finding or candidate on these nets says, with the project file of the board
    fn message(names: &str) -> String {
        let report = report_with(&Lay28, SHEET, &with_project(SHEET));
        let mut all = report.findings.iter().chain(&report.candidates);
        let own = all.find(|f| f.fingerprint_names() == names);
        own.expect("the board has the finding").message.clone()
    }

    #[test]
    fn an_assumed_rate_is_said() {
        assert!(message(HDMI).contains("at its top rate"));
    }

    // TP2 and TP3 stand side by side behind the 3 mm that one line is longer by
    #[test]
    fn skew_before_test_points_does_not_part_them() {
        let text = message(HOST);
        assert!(!text.contains("TP"), "{text}");
    }

    #[test]
    fn lines_on_different_layers_run_apart() {
        let text = message(LINK);
        assert!(text.contains("run apart"), "{text}");
    }

    #[test]
    fn past_the_limit_of_the_project_is_a_warning() {
        let own = "[checks.LAY-28]\nusb2 = 2\n";
        assert_eq!(level(own, HOST), Some(Severity::Warning));
        let wide = "[checks.LAY-28]\nusb2 = 4\n";
        assert!(levels(wide).iter().all(|(names, _)| names != HOST));
    }

    #[test]
    fn a_standard_allows_more_than_its_guide() {
        // The slowest a signal runs on a usual board, ps for each mm: between two planes in FR4
        const SLOWEST: f64 = 7.2;
        for link in [
            Link::Usb2,
            Link::Sata,
            Link::Hdmi,
            Link::DisplayPort,
            Link::Sgmii,
        ] {
            let limit = standard(link, None, false)
                .expect("the link has a limit")
                .value;
            let guide = META.param(setting(link)).expect("a setting").default;
            assert!(limit > guide * SLOWEST, "{link:?}: {limit} ps");
        }
        let source = standard(Link::Hdmi, None, false).expect("a limit").value;
        let input = standard(Link::Hdmi, None, true).expect("a limit").value;
        assert!(input > source, "{input} ps");
        assert!(is_assumed(Link::Hdmi, None, false));
        assert!(!is_assumed(Link::Hdmi, Some(HDMI_TOP), false));
        assert!(!is_assumed(Link::Hdmi, None, true));
        for link in [Link::Pcie, Link::Usb3, Link::Ddr, Link::Mdi] {
            assert_eq!(standard(link, None, false), None);
        }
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

    /// A fill of a net on the layer of this name over rectangles, each by two corners
    fn poured(layout: &Layout, net: &str, layer: &str, over: &[[(f64, f64); 2]]) -> Zone {
        let on = layout.copper();
        let on = on.into_iter().find(|l| *l.name == *layer);
        let on = on.expect("the board has the layer");
        let corners = |[a, b]: &[(f64, f64); 2]| {
            [(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)].map(|(x, y)| pt_mm(x, y))
        };
        Zone {
            name: None,
            net_name: Some(net.to_owned()),
            layers: vec![LayerSet::new(layer, Covers::One(on.role))],
            outline: corners(&[(108.0, 120.0), (164.0, 148.0)]).to_vec(),
            priority: 0,
            connect_pads: String::new(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: Vec::new(),
            filled: true,
            fills: over
                .iter()
                .map(|two| ZoneFill::new(on.clone(), &corners(two)).expect("the corners fit"))
                .collect(),
        }
    }

    /// Which of the USB pairs HOST, SLOW and AUX a check names, as findings or candidates, where the project file
    /// states a speed of 12 Mbit/s for SLOW and where it states none
    fn usb_pairs(
        check: &'static dyn Check,
        change: impl Fn(&mut Layout),
    ) -> [Vec<&'static str>; 2] {
        let mut design = crate::testing::design(SHEET);
        let layout = design.boards[0].layout.as_mut();
        change(layout.expect("the sheet has a board"));
        [with_project(SHEET), crate::RunOptions::default()].map(|mut opts| {
            // The planes of the pairs are 2.5 mm apart
            let set = opts.config.set_text("LAY-41.opening", "2");
            set.expect("the check has the setting");
            let report = crate::run_with(&[check], &design, &opts).expect("the check runs");
            let all = report.findings.iter().chain(&report.candidates);
            let names: String = all.map(|f| f.fingerprint_names().to_owned()).collect();
            let pairs = ["USB_HOST", "USB_SLOW", "USB_AUX"];
            pairs.into_iter().filter(|p| names.contains(p)).collect()
        })
    }

    /// The sheet with other names for the two nets of the pair SLOW and for the pins of its chip on them
    fn renamed(nets: [&str; 2], pins: [&str; 2]) -> erc_model::Design {
        let design = crate::testing::design(SHEET);
        let mut text = serde_json::to_string(&design).expect("a design is JSON");
        for (old, new) in ["/USB_SLOW_DP", "/USB_SLOW_DM"].iter().zip(nets) {
            text = text.replace(old, new);
        }
        let mut design: erc_model::Design = serde_json::from_str(&text).expect("the same design");
        let board = &mut design.boards[0];
        let chip = board.part_by_designator("U3").expect("the sheet has U3");
        for pin in &mut board.pins {
            match pin.name.as_str() {
                "DP" if pin.part == chip => pin.name = pins[0].to_owned(),
                "DM" if pin.part == chip => pin.name = pins[1].to_owned(),
                _ => {}
            }
        }
        design
    }

    /// How many nets of the board are known to be slow with this project file, and whether LAY-28 names the pair
    fn slow_and_judged(design: &erc_model::Design, project: &str, net: &str) -> (usize, bool) {
        let mut opts = crate::RunOptions::default();
        let file = ProjectFile::parse("t.berc.toml", project).expect("a project file");
        opts.config.overlay(&file.config);
        let cx = Ctx::new(design, erc_model::BoardId(0), None, &opts.config);
        let report = crate::run_with(&[&Lay28], design, &opts).expect("the check runs");
        let mut all = report.findings.iter().chain(&report.candidates);
        let judged = all.any(|f| f.fingerprint_names().contains(net));
        (slow_usb(&cx).len(), judged)
    }

    #[test]
    fn names_tell_full_speed() {
        const PLAIN: [&str; 2] = ["DP", "DM"];
        const OWN: [&str; 2] = ["/USB_SLOW_DP", "/USB_SLOW_DM"];
        const FULL: [&str; 2] = ["/USBFS_D_P", "/USBFS_D_N"];
        const OTG_FS: [&str; 2] = ["PA12/USB_OTG_FS_DP", "PA11/USB_OTG_FS_DM"];
        const OTG_HS: [&str; 2] = ["PB15/USB_OTG_HS_DP", "PB14/USB_OTG_HS_DM"];
        for (nets, pins, slow) in [
            (OWN, PLAIN, false),
            (FULL, PLAIN, true),
            (["/USB_FS_DP", "/USB_FS_DM"], PLAIN, true),
            (OWN, OTG_FS, true),
            // The name for high speed alone tells nothing, and against one for full speed neither counts
            (OWN, OTG_HS, false),
            (FULL, OTG_HS, false),
        ] {
            let design = renamed(nets, pins);
            let found = slow_and_judged(&design, "", nets[0]);
            assert_eq!(
                found,
                (if slow { 2 } else { 0 }, !slow),
                "{nets:?} {pins:?}"
            );
        }
        // The stated speed goes before the names
        let design = renamed(FULL, OTG_FS);
        let fast = "[nets.\"/USBFS_D_P\"]\nspeed = \"480M\"\n";
        assert_eq!(slow_and_judged(&design, fast, FULL[0]), (0, true));
    }

    // Each pair along the edge of a ground plane that is slotted below it, then one line of each to the other side over
    // 3.3 V: the pair at full speed is left out, and only where its rate is known
    #[test]
    fn a_pair_at_full_speed_needs_no_plane() {
        let wanted = [
            vec!["USB_HOST", "USB_AUX"],
            vec!["USB_HOST", "USB_SLOW", "USB_AUX"],
        ];
        let rows = [(120.0, 127.5), (130.0, 135.5), (138.0, 143.5)];
        let slotted = |layout: &mut Layout| {
            let over = rows.map(|(top, bottom)| {
                [(108.0, 139.0), (141.0, 164.0)].map(|(a, b)| [(a, top), (b, bottom)])
            });
            let ground = poured(layout, "/GND", "In1.Cu", over.as_flattened());
            layout.zones.push(ground);
        };
        assert_eq!(usb_pairs(&Lay26, slotted), wanted, "LAY-26");
        assert_eq!(usb_pairs(&Lay41, slotted), wanted, "LAY-41");

        let changed = |layout: &mut Layout| {
            let layers = layout.copper();
            let (top, bottom) = (layers[0].clone(), layers[layers.len() - 1].clone());
            let holes = [120.0, 145.0];
            for (net, y) in [
                ("/USB_HOST_DP", 126.0),
                ("/USB_SLOW_DP", 134.0),
                ("/USB_AUX_DP", 142.0),
            ] {
                let is_whole =
                    |t: &Track| t.net_name.as_deref() == Some(net) && t.start.y == t.end.y;
                let at = layout.tracks.iter().position(is_whole);
                let whole = layout.tracks.remove(at.expect("the line has a track"));
                for (layer, from, to) in [
                    (&top, 112.0, holes[0]),
                    (&bottom, holes[0], holes[1]),
                    (&top, holes[1], 160.0),
                ] {
                    layout.tracks.push(Track {
                        layer: layer.clone(),
                        start: pt_mm(from, y),
                        end: pt_mm(to, y),
                        ..whole.clone()
                    });
                }
                for x in holes {
                    layout.vias.push(Via {
                        at: pt_mm(x, y),
                        size: 600_000,
                        drill: 300_000,
                        layers: vec![top.clone(), bottom.clone()],
                        kind: "through".to_owned(),
                        net_name: Some(net.to_owned()),
                        cover: ViaCover::default(),
                    });
                }
            }
            let over = [(108.0, 119.0), (121.0, 144.0), (146.0, 164.0)]
                .map(|(a, b)| [(a, 120.0), (b, 148.0)]);
            for (net, layer) in [("/GND", "In1.Cu"), ("/+3V3", "In2.Cu")] {
                let plane = poured(layout, net, layer, &over);
                layout.zones.push(plane);
            }
        };
        assert_eq!(usb_pairs(&Lay27, changed), wanted, "LAY-27");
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
