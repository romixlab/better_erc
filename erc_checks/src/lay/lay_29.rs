//! `LAY-29` Bus lines of unequal length

use super::lay_28::{Level, SLACK_NM, apart_by, ends, in_mm, is_set, leave_out, length, size};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::line::{Difference, Line, Way, lines, widest};
use erc_analysis::buses::InterfaceKind;
use erc_analysis::fast::{Group, Limit, Link, Role};
use erc_model::layout::BoardData;
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay29;

const DDR: &str = "Microchip SDRAM hardware aspects, after Micron TN-46-14";
const MIPI: &str =
    "TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-7 and A-8, CSI lane skew";

const RGMII: &str = "RGMII timing, 1.2 ns of setup and hold at the sender and 1 ns at the receiver, as in TI SNLS484J, \
                     DP83867IR, RGMII timing";
const SD: &str = "SD Physical Layer Specification 9.10, SDR104 at 208 MHz";
const EMMC: &str = "JEDEC JESD84-B51, HS400 at 200 MHz with two bits for each clock";
const XSPI: &str = "JEDEC JESD251, 200 MHz with two bits for each clock";
const SDRAM: &str =
    "the fastest SDRAM with a single data rate, 200 MHz, such as ISSI IS42S16400J-5";
const RMII: &str = "RMII specification, a reference clock of 50 MHz";
const GMII: &str = "IEEE 802.3, clause 35, a GMII clock of 125 MHz";
const DPHY: &str = "MIPI D-PHY 1.2, 2.5 Gbit/s for each lane";

/// The setting with the part of a bit that a difference may take
const BIT_PART: &str = "bit_part";

static META: CheckMeta = CheckMeta {
    id: "LAY-29",
    category: "LAY",
    severity: Severity::Error,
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
            "rgmii",
            1.524,
            "how much the four data lines of one direction of RGMII may differ",
        ),
        in_mm(
            "rgmii_clock",
            30.0,
            "how much the clock of RGMII may differ from its data before the bus is listed as a candidate",
        ),
        in_mm("rmii", 50.8, "how much the lines of RMII or MII may differ"),
        in_mm(
            "ddr_byte",
            1.27,
            "how much the data, mask and strobe of a DDR byte lane may differ",
        ),
        in_mm(
            "ddr_address",
            10.16,
            "how much an address or command line of DDR may differ from the clock",
        ),
        in_mm(
            "sd",
            10.0,
            "how much the data lines and the clock of SD or eMMC may differ, and the clock and CMD",
        ),
        in_mm(
            "qspi",
            10.0,
            "how much the data lines and the clock of Quad or Octo-SPI may differ",
        ),
        Param {
            name: "mipi",
            default: 40.0,
            unit: "ps",
            doc: "how much the lanes of MIPI CSI or DSI and their clock may differ",
            choices: &[],
        },
        Param {
            name: BIT_PART,
            default: 0.1,
            unit: "",
            doc: "which part of a bit the lines of a bus may differ by where its clock decides",
            choices: &[],
        },
    ],
};

/// What the timing of RGMII leaves the board: the sender gives 1.2 ns of setup and of hold, the receiver needs 1 ns, ps
const RGMII_LEFT: f64 = 200.0;

/// A delay from which a clock that arrives after its data is meant to: RGMII asks the receiver for at least 1 ns
/// between them, and a board may give it with a longer clock line, ps
const CLOCK_DELAY: f64 = 1_000.0;

/// What says how much is too much, past the length of the layout guide
#[derive(Clone, Copy, Debug)]
enum Bound {
    /// The timing of the standard leaves the board this much, ps
    Timing(Limit),
    /// The clock decides: a part of a bit at the rate that the project states or the bus always has, bit/s, else at
    /// the top rate that its standard knows
    Clock { fixed: bool, top: Limit },
    /// Only the guide, and a part of a bit where the project states the rate
    Guide,
    /// No document says anything
    Nothing,
}

/// What is compared, and what it may differ by
struct Rule {
    setting: &'static str,
    /// Where the default is from; `None` for a chosen value
    source: Option<&'static str>,
    bound: Bound,
    /// The signals that have to match each other, one list for each comparison
    sets: Vec<Vec<usize>>,
    /// Of a difference past the limit
    severity: Severity,
}

/// The bit rate of a line that the project states, by the net that states it
#[derive(Clone, Copy, Debug)]
struct Stated {
    net: NetId,
    rate: f64,
}

/// A line of a bus from the part that drives it to another one
#[derive(Clone)]
struct Wire<'a> {
    line: &'a Line,
    signal: String,
    is_clock: bool,
    way: Way,
}

/// The two lines of a bus that differ most
struct Worst<'a> {
    long: Wire<'a>,
    short: Wire<'a>,
    more: Difference,
    ends: [PartId; 2],
    level: Level,
}

/// A bus with its lines, each with whether it is the clock
struct Bus {
    group: Group,
    found: Vec<(Line, bool)>,
    stated: Option<Stated>,
}

/// A bus whose lines differ by too much
struct Broken<'a> {
    bus: &'a Bus,
    rule: Rule,
    worst: Worst<'a>,
    clock: Option<Wire<'a>>,
}

/// The signal a net is on its bus, as data sheets write it; empty where none is known
fn signal(cx: &Ctx, net: NetId) -> String {
    let lines = cx.interfaces().interfaces.iter().flat_map(|i| &i.lines);
    let mut own = lines.filter(|l| l.net == net);
    own.next().map(|l| l.signal.clone()).unwrap_or_default()
}

/// Whether a signal of a DRAM belongs to a byte lane
fn is_byte(signal: &str) -> bool {
    signal.starts_with("DQ") || signal.contains("DM")
}

/// The bit rate of the lines of a group that the project states: by the speed of a data line, else by that of a clock.
/// A DDR byte lane and MIPI carry two bits for each clock, every other bus one.
fn stated_rate(cx: &Ctx, group: &Group) -> Option<Stated> {
    let speed = |net: NetId| {
        let rate = cx.project_net(net)?.speed?;
        Some(Stated { net, rate })
    };
    let faster = |a: Stated, b: Stated| if b.rate > a.rate { b } else { a };
    let data = group.lines.iter().filter_map(|n| speed(*n)).reduce(faster);
    if data.is_some() {
        return data;
    }
    let first = *group.lines.first()?;
    let mut all = cx.interfaces().interfaces.iter();
    let own = all.find(|i| i.lines.iter().any(|l| l.net == first));
    let is_clock = |net: NetId| {
        let fast = cx.fast_nets().get(net);
        fast.is_some_and(|f| f.role == Role::Clock)
    };
    let others = own.iter().flat_map(|i| &i.lines).map(|l| l.net);
    let clocks = group
        .clock
        .into_iter()
        .chain(others.filter(|n| is_clock(*n)));
    let clock = clocks.filter_map(speed).reduce(faster)?;
    let is_double = match group.link {
        Link::Mipi => true,
        Link::Ddr => is_byte(&signal(cx, first)) && has_signal(cx, first, &["DQS", "LDQS", "UDQS"]),
        _ => false,
    };
    Some(Stated {
        rate: clock.rate * if is_double { 2.0 } else { 1.0 },
        ..clock
    })
}

/// Whether the bus with this net has a line whose signal begins like that
fn has_signal(cx: &Ctx, net: NetId, start: &[&str]) -> bool {
    let mut all = cx.interfaces().interfaces.iter();
    let own = all.find(|i| i.lines.iter().any(|l| l.net == net));
    own.is_some_and(|i| {
        let mut signals = i.lines.iter().map(|l| &l.signal);
        signals.any(|s| start.iter().any(|start| s.starts_with(start)))
    })
}

/// The clock of the bus with this net; of a differential one its positive line
fn bus_clock(cx: &Ctx, net: NetId) -> Option<NetId> {
    let mut all = cx.interfaces().interfaces.iter();
    let own = all.find(|i| i.lines.iter().any(|l| l.net == net))?;
    let clock = own.lines.iter().find(|l| {
        let name = l.signal.trim_end_matches('+');
        let name = name.trim_end_matches(|c: char| c.is_ascii_digit());
        matches!(name, "CK" | "CLK")
    });
    clock.map(|l| l.net)
}

/// The bus groups of the board, and for each MIPI link its lanes with their clock. The clock of an SDRAM samples its
/// data too, where it has no strobes.
fn groups(cx: &Ctx) -> Vec<Group> {
    let fast = cx.fast_nets();
    let mut out = fast.groups.clone();
    for group in &mut out {
        let first = group.lines.first().copied();
        let has_strobe = |net: NetId| has_signal(cx, net, &["DQS", "LDQS", "UDQS"]);
        if group.link == Link::Ddr && group.clock.is_none() {
            group.clock = first
                .filter(|net| !has_strobe(*net))
                .and_then(|net| bus_clock(cx, net));
        }
    }
    let links = cx.interfaces().interfaces.iter();
    for link in links.filter(|i| i.kind == InterfaceKind::Mipi) {
        let on = |net: NetId| link.lines.iter().any(|l| l.net == net);
        let lanes: Vec<NetId> = fast
            .pairs
            .iter()
            .filter(|p| p.link == Link::Mipi && on(p.positive))
            .map(|p| p.positive)
            .collect();
        let is_clock = |net: &NetId| fast.get(*net).is_some_and(|f| f.role == Role::Clock);
        let (clocks, lines): (Vec<NetId>, Vec<NetId>) = lanes.into_iter().partition(is_clock);
        if !lines.is_empty() {
            out.push(Group {
                name: link.name.clone().unwrap_or_else(|| "MIPI".to_owned()),
                link: Link::Mipi,
                clock: clocks.first().copied(),
                lines,
            });
        }
    }
    out
}

/// The comparisons of a bus: every line with every other one, or each only with the clock
fn rules(cx: &Ctx, group: &Group, wires: &[Wire]) -> Vec<Rule> {
    let pick = |wanted: &dyn Fn(&Wire) -> bool| -> Vec<usize> {
        (0..wires.len()).filter(|i| wanted(&wires[*i])).collect()
    };
    let all = || vec![pick(&|_| true)];
    let with_clock = |line: &dyn Fn(&Wire) -> bool| -> Vec<Vec<usize>> {
        let clocks = pick(&|w| w.is_clock);
        let own = pick(&|w| !w.is_clock && line(w));
        own.iter()
            .flat_map(|i| clocks.iter().map(|c| vec![*i, *c]))
            .collect()
    };
    let source = group.link.limits().group_skew.map(|limit| limit.source);
    let first = group.lines.first().copied();
    let has = |start: &[&str]| first.is_some_and(|net| has_signal(cx, net, start));
    let rule = |setting, source, bound, sets, severity| Rule {
        setting,
        source,
        bound,
        sets,
        severity,
    };
    let limit = |value, source| Limit { value, source };
    let clocked = |value, source| Bound::Clock {
        fixed: false,
        top: limit(value, source),
    };
    let fixed = |value, source| Bound::Clock {
        fixed: true,
        top: limit(value, source),
    };
    let error = Severity::Error;
    let warning = Severity::Warning;
    match group.link {
        Link::Rgmii if has(&["TXD4", "RXD4"]) => {
            let lines = vec![pick(&|w| !w.is_clock)];
            vec![rule("rgmii", None, fixed(125e6, GMII), lines, error)]
        }
        Link::Rgmii => {
            let data = |w: &Wire| {
                let number = ["TXD", "RXD"].iter().find_map(|s| w.signal.strip_prefix(s));
                number.is_some_and(|n| matches!(n, "0" | "1" | "2" | "3"))
            };
            let timing = Bound::Timing(limit(RGMII_LEFT, RGMII));
            // The guide is silent on the control line, the timing is the same for it
            let control = vec![pick(&|w| !w.is_clock)];
            let clock = with_clock(&|_| true);
            vec![
                rule("rgmii", source, timing, vec![pick(&data)], error),
                rule("rgmii", None, timing, control, error),
                rule("rgmii_clock", None, Bound::Nothing, clock, error),
            ]
        }
        Link::Ddr => {
            // A memory without a strobe is an SDRAM of a single data rate, which leaves far more time
            let bound = if has(&["DQS", "LDQS", "UDQS"]) {
                Bound::Guide
            } else {
                clocked(200e6, SDRAM)
            };
            if wires.iter().any(|w| !w.is_clock && is_byte(&w.signal)) {
                vec![rule("ddr_byte", Some(DDR), bound, all(), error)]
            } else {
                let sets = with_clock(&|_| true);
                vec![rule("ddr_address", Some(DDR), bound, sets, error)]
            }
        }
        Link::Sd => {
            // Only eMMC has eight data lines, and only with them its fastest mode
            let bound = if has(&["D7"]) {
                clocked(400e6, EMMC)
            } else {
                clocked(208e6, SD)
            };
            let mut sets = vec![pick(&|w| w.signal != "CMD")];
            sets.extend(with_clock(&|w| w.signal == "CMD"));
            vec![rule("sd", source, bound, sets, warning)]
        }
        Link::Qspi => vec![rule("qspi", source, clocked(400e6, XSPI), all(), warning)],
        Link::Rmii => vec![rule("rmii", source, fixed(50e6, RMII), all(), warning)],
        Link::Mipi => vec![rule(
            "mipi",
            Some(MIPI),
            clocked(2.5e9, DPHY),
            all(),
            warning,
        )],
        _ => Vec::new(),
    }
}

impl Rule {
    /// How bad a difference is; `None` where it is within the limits
    fn level(&self, cx: &Ctx, more: &Difference, stated: Option<Stated>) -> Option<Level> {
        let limit = cx.param(&META, self.setting);
        let ps = more.least_ps()?;
        let past_guide = if self.setting == "mipi" {
            ps > limit
        } else {
            more.least_nm()? > limit * NM_PER_MM + SLACK_NM
        };
        if is_set(cx, &META, self.setting) {
            return past_guide.then_some(Level::Limit);
        }
        let past_bit = |rate: f64| ps > bit_part(cx, rate);
        match self.bound {
            Bound::Timing(limit) if ps > limit.value => Some(Level::Limit),
            Bound::Clock { fixed, top } => {
                let known = stated.map(|s| s.rate).or(fixed.then_some(top.value));
                // At the top rate this is the guide's figure for MIPI, and far more than it for the others
                let level = if known.is_some() {
                    Level::Limit
                } else {
                    Level::Guide
                };
                past_bit(known.unwrap_or(top.value)).then_some(level)
            }
            Bound::Guide if past_guide && stated.is_some_and(|s| past_bit(s.rate)) => {
                Some(Level::Limit)
            }
            Bound::Nothing => past_guide.then_some(Level::Candidate),
            Bound::Timing(_) | Bound::Guide => {
                let level = if self.source.is_some() {
                    Level::Guide
                } else {
                    Level::Candidate
                };
                past_guide.then_some(level)
            }
        }
    }

    /// The two lines that surely differ by more than they may, the worst ones of this rule
    fn broken<'a>(
        &self,
        cx: &Ctx,
        wires: &[Wire<'a>],
        ends: [PartId; 2],
        stated: Option<Stated>,
    ) -> Option<Worst<'a>> {
        let mut worst: Option<Worst> = None;
        for set in &self.sets {
            let ways: Vec<Way> = set.iter().map(|i| wires[*i].way.clone()).collect();
            let Some((a, b, more)) = widest(&ways) else {
                continue;
            };
            let Some(level) = self.level(cx, &more, stated) else {
                continue;
            };
            let [long, short] = [a, b].map(|i| wires[set[i]].clone());
            let meant = self.setting == "rgmii_clock"
                && long.is_clock
                && more.least_ps().is_some_and(|ps| ps >= CLOCK_DELAY);
            let is_worse = worst
                .as_ref()
                .is_none_or(|w| (level, more.least_nm()) > (w.level, w.more.least_nm()));
            if !meant && is_worse {
                worst = Some(Worst {
                    long,
                    short,
                    more,
                    ends,
                    level,
                });
            }
        }
        worst
    }

    /// What the lines may differ by, for a message, and the facts that it rests on
    fn allowed(&self, cx: &Ctx, level: Level, stated: Option<Stated>) -> (String, Vec<Fact>) {
        let limit = cx.param(&META, self.setting);
        let guide = if self.setting == "mipi" {
            format!("{limit} ps")
        } else {
            length(cx, limit * NM_PER_MM)
        };
        let set = is_set(cx, &META, self.setting);
        let sheet = |doc: &str| Provenance::Datasheet { doc: doc.into() };
        let of_guide = match self.source.filter(|_| !set) {
            Some(doc) => ("layout guide", guide.clone(), sheet(doc)),
            None => ("limit", guide.clone(), cx.param_source(&META, self.setting)),
        };
        if set {
            return (guide, vec![of_guide]);
        }
        let part = cx.param(&META, BIT_PART) * 100.0;
        let of_bit = |rate: f64| format!("{:.0} ps, {part:.0} % of a bit", bit_part(cx, rate));
        let mbit = |rate: f64| format!("{:.0} Mbit/s for each line", rate / 1e6);
        let by_project = |s: Stated| {
            let name = &cx.board().net(s.net).name;
            let source = Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.speed", toml_key(name)),
            };
            ("rate", mbit(s.rate), source)
        };
        match (self.bound, stated) {
            (Bound::Timing(limit), _) if level == Level::Limit => {
                let text = format!("{:.0} ps", limit.value);
                let fact = ("limit", text.clone(), sheet(limit.source));
                (
                    format!("the {text} that its timing leaves the board"),
                    vec![fact],
                )
            }
            (Bound::Clock { .. }, Some(stated)) => (of_bit(stated.rate), vec![by_project(stated)]),
            (Bound::Guide, Some(stated)) if level == Level::Limit => {
                (of_bit(stated.rate), vec![by_project(stated), of_guide])
            }
            (Bound::Clock { fixed, top }, None) => {
                let name = if fixed { "rate" } else { "top rate" };
                let fact = (name, mbit(top.value), sheet(top.source));
                let at = if fixed {
                    ""
                } else {
                    " at the top rate of the bus"
                };
                (format!("{}{at}", of_bit(top.value)), vec![fact])
            }
            _ if self.source.is_some() => {
                (format!("the {guide} of the layout guide"), vec![of_guide])
            }
            _ => (guide, vec![of_guide]),
        }
    }
}

/// A fact of a finding: its name, its value and its source
type Fact = (&'static str, String, Provenance);

/// The part of a bit that the lines may differ by at a bit rate, ps
fn bit_part(cx: &Ctx, rate: f64) -> f64 {
    cx.param(&META, BIT_PART) * 1e12 / rate
}

/// The lines of a group between two parts, each with its way; a line without copper between them is left out
fn wires<'a>(
    cx: &Ctx,
    board: &BoardCopper,
    found: &'a [(Line, bool)],
    [from, to]: [PartId; 2],
) -> Vec<Wire<'a>> {
    let wire = |(line, is_clock): &'a (Line, bool)| {
        let way = board.way(&line.hops(cx.board(), board, from, to)?)?;
        Some(Wire {
            line,
            signal: signal(cx, line.nets[0]),
            is_clock: *is_clock,
            way: leave_out(cx, &META, line, way)?,
        })
    };
    found.iter().filter_map(wire).collect()
}

/// The lines of a group with the nets on both sides of the parts in series, each with whether it is the clock. A clock
/// that also goes to a part without any of the data is not sent along with it, such as the one that an oscillator
/// gives both ends of RMII, and is left out. The clock of a DDR bus stays, also where it goes on to a
/// memory with other bytes.
fn lines_of(cx: &Ctx, group: &Group) -> Vec<(Line, bool)> {
    let fast = cx.fast_nets();
    let clocks = fast
        .clocks_iter()
        .filter(|f| f.link == group.link)
        .map(|f| f.net);
    let mut nets: Vec<NetId> = group.lines.iter().copied().chain(clocks).collect();
    nets.extend(group.clock);
    let has = |line: &Line, net: NetId| line.nets.contains(&net);
    let mut out: Vec<(Line, bool)> = Vec::new();
    for line in lines(cx.conduction(), &nets) {
        if group.clock.is_some_and(|clock| has(&line, clock)) {
            out.push((line, true));
        } else if group.lines.iter().any(|net| has(&line, *net)) {
            out.push((line, false));
        }
    }
    let data: BTreeSet<PartId> = out
        .iter()
        .filter(|(_, is_clock)| !is_clock)
        .flat_map(|(line, _)| ends(cx, &[line]))
        .collect();
    out.retain(|(line, is_clock)| {
        !is_clock
            || group.link == Link::Ddr
            || ends(cx, &[line]).iter().all(|part| data.contains(part))
    });
    out
}

/// The two parts that lines go between, each couple of them that shares two lines or more: the controller, or where
/// none is known the part with the most lines, and each other one
fn couples(cx: &Ctx, found: &[(Line, bool)]) -> Vec<[PartId; 2]> {
    let mut on: BTreeMap<PartId, usize> = BTreeMap::new();
    let mut first: BTreeMap<PartId, usize> = BTreeMap::new();
    for (line, _) in found {
        let parts = ends(cx, &[line]);
        for part in &parts {
            *on.entry(*part).or_default() += 1;
        }
        if let Some(part) = parts.first() {
            *first.entry(*part).or_default() += 1;
        }
    }
    let most = |part: &PartId| (first.get(part).copied().unwrap_or(0), on[part]);
    let Some(from) = on.keys().copied().max_by_key(most) else {
        return Vec::new();
    };
    on.iter()
        .filter(|(part, lines)| **part != from && **lines > 1)
        .map(|(part, _)| [from, *part])
        .collect()
}

/// What is worst about a bus: the worst of its rules, a broken limit before a guide, between the two parts where it is
/// worst
fn broken<'a>(cx: &Ctx, board: &BoardCopper, bus: &'a Bus) -> Option<Broken<'a>> {
    let mut out: Option<Broken> = None;
    for ends in couples(cx, &bus.found) {
        let wires = wires(cx, board, &bus.found, ends);
        for rule in rules(cx, &bus.group, &wires) {
            let Some(worst) = rule.broken(cx, &wires, ends, bus.stated) else {
                continue;
            };
            let key = |w: &Worst| (w.level, w.more.least_nm());
            if out.as_ref().is_none_or(|b| key(&worst) > key(&b.worst)) {
                out = Some(Broken {
                    bus,
                    rule,
                    worst,
                    clock: wires.iter().find(|w| w.is_clock).cloned(),
                });
            }
        }
    }
    out
}

/// One finding for the groups of lines of a bus that break the same limit, the worst one first
fn finding(cx: &Ctx, all: &[Broken]) -> Option<Finding> {
    let (first, others) = all.split_first()?;
    let b = cx.board();
    let name = |wire: &Wire| b.net(wire.line.nets[0]).name.clone();
    let differ = |of: &Broken| {
        let [from, to] = of.worst.ends.map(|p| b.part(p).designator.as_str());
        format!(
            "differ by {} from {from} to {to}: {} is the longest and {} the shortest",
            apart_by(cx, &of.worst.more),
            name(&of.worst.long),
            name(&of.worst.short)
        )
    };
    let source = Provenance::Board {
        file: b.layout.as_ref()?.file.clone(),
    };
    let Broken {
        bus,
        rule,
        worst,
        clock,
    } = first;
    let (allowed, limits) = rule.allowed(cx, worst.level, bus.stated);
    let among = if others.is_empty() {
        String::new()
    } else {
        format!(", the worst of {} such groups of lines", all.len())
    };
    let sized = |wire: &Wire| format!("{}, {}", name(wire), size(cx, &wire.way));
    let nets = all.iter().flat_map(|of| &of.bus.found);
    let mut out = cx
        .finding(&META)
        .nets(nets.flat_map(|(line, _)| &line.nets).copied())
        .related_parts(all.iter().flat_map(|of| of.worst.ends))
        .message(format!(
            "the lines of {} {}, more than {allowed}{among}",
            bus.group.name,
            differ(first)
        ))
        .fact("longest", sized(&worst.long), source.clone())
        .fact("shortest", sized(&worst.short), source.clone());
    let is_shown = |c: &Wire| [&worst.long, &worst.short].iter().any(|w| w.line == c.line);
    if let Some(clock) = clock.as_ref().filter(|c| !is_shown(c)) {
        out = out.fact("clock", sized(clock), source.clone());
    }
    for other in others {
        out = out.fact(other.bus.group.name.as_str(), differ(other), source.clone());
    }
    for (name, value, source) in limits {
        out = out.fact(name, value, source);
    }
    out = out.fix(
        "add length to the short lines; where the footprint leaves it out, state the length inside the package for each \
         pad; where the bus runs slower, state its speed in the project file; where the controller or the other part \
         shifts the lines by its delay settings, waive the finding with that reason",
    );
    let out = match worst.level {
        Level::Limit => out.severity(rule.severity),
        Level::Guide => out.severity(Severity::Suggestion),
        Level::Candidate => out.severity(rule.severity).candidate(),
    };
    Some(out.build())
}

impl Check for Lay29 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each group of lines the ways from the controller to each other part, and the two that differ most of those
    /// that have to match. One finding for the groups of a bus that break the same limit.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let buses: Vec<Bus> = groups(cx)
            .into_iter()
            .map(|group| Bus {
                found: lines_of(cx, &group),
                stated: stated_rate(cx, &group),
                group,
            })
            .collect();
        let interface = |bus: &Bus| {
            let mut all = cx.interfaces().interfaces.iter();
            let has = |net: NetId| bus.group.lines.contains(&net);
            all.position(|i| i.lines.iter().any(|l| has(l.net)))
        };
        let mut found: BTreeMap<(Option<usize>, &str, Level), Vec<Broken>> = BTreeMap::new();
        for bus in &buses {
            if let Some(broken) = broken(cx, board, bus) {
                let setting = broken.rule.setting;
                // Where the clock decides, the limit of all groups is the same part of a bit
                let by_clock = matches!(broken.rule.bound, Bound::Clock { .. });
                let limit = if by_clock && !is_set(cx, &META, setting) {
                    BIT_PART
                } else {
                    setting
                };
                let key = (interface(bus), limit, broken.worst.level);
                found.entry(key).or_default().push(broken);
            }
        }
        let nm = |of: &Broken| of.worst.more.least_nm().unwrap_or(0.0);
        for all in found.values_mut() {
            all.sort_by(|a, b| nm(b).total_cmp(&nm(a)));
        }
        found.values().filter_map(|all| finding(cx, all)).collect()
    }
}

inventory::submit!(Registered(&Lay29));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;
    use crate::testing::{report_with, with_project};

    const SHEET: &str = "lay-29_bus_lengths";
    const CSI: &str = "LAY-29:net /CSI_CLK_P|net /CSI_D0_P";
    const ADDRESS: &str = "LAY-29:net /M_A0|net /M_A1|net /M_A2|net /M_CK_P";
    const BYTE: &str = "LAY-29:net /M_DM|net /M_DQ0|net /M_DQ1|net /M_DQ2|net /M_DQ3|net /M_DQ4|net /M_DQ5|net /M_DQ6|\
                        net /M_DQ7|net /M_DQS_P";
    const QSPI: &str =
        "LAY-29:net /QSPI_IO0|net /QSPI_IO1|net /QSPI_IO2|net /QSPI_IO3|net /QSPI_SCK";
    const SDRAM: &str = "LAY-29:net /SDRAM_A0|net /SDRAM_A1|net /SDRAM_A2|net /SDRAM_CLK|net /SDRAM_DQ0|\
                         net /SDRAM_DQ1|net /SDRAM_DQ2|net /SDRAM_DQ3|net /SDRAM_DQ4|net /SDRAM_DQ5|net /SDRAM_DQ6|\
                         net /SDRAM_DQ7|net /SDRAM_DQM";
    const TRANSMIT: &str = "LAY-29:net /RGMII_TXD0|net /RGMII_TXD1|net /RGMII_TXD2|net /RGMII_TXD3|net /RGMII_TX_CLK|\
                            net /RGMII_TX_CTL";

    /// The findings on the test board with this project file, each with its severity, a candidate without
    fn levels(project: &str) -> Vec<(String, Option<Severity>)> {
        let mut opts = with_project(SHEET);
        let file = ProjectFile::parse("t.berc.toml", project).expect("a project file");
        opts.config.overlay(&file.config);
        let report = report_with(&Lay29, SHEET, &opts);
        let sure = report.findings.iter().map(|f| (f, Some(f.severity())));
        let all = sure.chain(report.candidates.iter().map(|f| (f, None)));
        let mut out: Vec<(String, Option<Severity>)> = all
            .map(|(f, severity)| (f.fingerprint_names().to_owned(), severity))
            .collect();
        out.sort();
        out
    }

    /// The severity of a finding on the test board where a net has this speed, `None` without the finding
    fn at(net: &str, speed: &str, names: &str) -> Option<Severity> {
        let all = levels(&format!("[nets.\"{net}\"]\nspeed = \"{speed}\"\n"));
        let own = all.into_iter().find(|(name, _)| name == names)?;
        Some(own.1.expect("the finding is no candidate"))
    }

    // RGMII TXD3 is 40 mm longer, 235 ps, which breaks the timing of the bus. IO3 of the flash is 56 mm longer, the
    // address line A0 20 mm, DQ7 3 mm, and a MIPI lane 10 mm longer than its clock: past a guide, or past a tenth of a
    // bit at a top rate that the bus may not run at. The receive side of RGMII is right, and so is RMII: its clock
    // comes from an oscillator, so its length does not matter. The clock of the SDRAM is 100 mm longer than its other
    // lines.
    #[test]
    fn the_timing_is_a_limit_and_a_guide_suggests() {
        let suggestion = Some(Severity::Suggestion);
        let wanted = [
            (CSI, suggestion),
            (ADDRESS, suggestion),
            (BYTE, suggestion),
            (QSPI, suggestion),
            (TRANSMIT, Some(Severity::Error)),
            (SDRAM, suggestion),
        ];
        let wanted = wanted.map(|(names, severity)| (names.to_owned(), severity));
        assert_eq!(levels(""), wanted);
    }

    // 56 mm are 329 ps: a tenth of a bit at 304 Mbit/s
    #[test]
    fn a_stated_clock_decides() {
        assert_eq!(at("/QSPI_SCK", "50M", QSPI), None);
        assert_eq!(at("/QSPI_SCK", "133M", QSPI), None);
        assert_eq!(at("/QSPI_SCK", "400M", QSPI), Some(Severity::Warning));
        assert_eq!(at("/QSPI_IO0", "400M", QSPI), Some(Severity::Warning));
        // 10 mm are 59 ps, and the clock of a MIPI link has two bits in each period
        assert_eq!(at("/CSI_CLK_P", "400M", CSI), None);
        assert_eq!(at("/CSI_CLK_P", "1000M", CSI), Some(Severity::Warning));
    }

    // 100 mm are 587 ps: a tenth of a bit at 170 Mbit/s. Without strobes the clock samples the data too, and both
    // groups are one finding.
    #[test]
    fn the_clock_of_an_sdram_samples_its_data() {
        assert_eq!(at("/SDRAM_CLK", "133M", SDRAM), None);
        assert_eq!(at("/SDRAM_CLK", "200M", SDRAM), Some(Severity::Error));
    }

    // No tenth of a bit makes up for the guide of a DDR memory, whose inputs need far more of it
    #[test]
    fn a_stated_clock_makes_ddr_an_error() {
        assert_eq!(at("/M_CK_P", "933M", ADDRESS), Some(Severity::Error));
        assert_eq!(at("/M_CK_P", "933M", BYTE), Some(Severity::Suggestion));
        assert_eq!(at("/M_CK_P", "400M", ADDRESS), Some(Severity::Suggestion));
    }

    // RXD3 is 1 mm longer, so a limit of 0.5 mm is broken in both directions
    #[test]
    fn the_groups_of_a_bus_are_one_finding() {
        let all = levels("[checks.LAY-29]\nrgmii = 0.5\n");
        let own: Vec<&String> = all
            .iter()
            .map(|(names, _)| names)
            .filter(|names| names.contains("/RGMII_"))
            .collect();
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].contains("/RGMII_TXD3"), "{own:?}");
        assert!(own[0].contains("/RGMII_RXD3"), "{own:?}");
    }

    #[test]
    fn past_the_limit_of_the_project_is_no_suggestion() {
        let all = levels("[checks.LAY-29]\nqspi = 40\n");
        assert!(all.contains(&(QSPI.to_owned(), Some(Severity::Warning))));
        let all = levels("[checks.LAY-29]\nqspi = 60\n");
        assert!(all.iter().all(|(names, _)| names != QSPI));
    }

    // The defaults are the limits that the analysis knows with their documents
    #[test]
    fn the_settings_are_the_limits_of_the_documents() {
        for (link, name) in [
            (Link::Rgmii, "rgmii"),
            (Link::Rmii, "rmii"),
            (Link::Ddr, "ddr_byte"),
            (Link::Sd, "sd"),
            (Link::Qspi, "qspi"),
        ] {
            let limit = link.limits().group_skew.expect("the link has a limit");
            let own = META.param(name).expect("the link has a setting");
            assert!(
                (own.default * NM_PER_MM - limit.value).abs() < 1.0,
                "{name}"
            );
        }
    }
}
