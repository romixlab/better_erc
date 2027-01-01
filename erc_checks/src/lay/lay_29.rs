//! `LAY-29` Bus lines of unequal length

use super::lay_28::{SLACK_NM, apart_by, ends, in_mm, is_set, leave_out, length, size};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::line::{Difference, Line, Way, lines, widest};
use erc_analysis::buses::InterfaceKind;
use erc_analysis::fast::{Group, Link, Role};
use erc_model::layout::BoardData;
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay29;

const DDR: &str = "Microchip SDRAM hardware aspects, after Micron TN-46-14";
const MIPI: &str =
    "TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-7 and A-8, CSI lane skew";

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
    ],
};

/// A delay from which a clock that arrives after its data is meant to: RGMII asks the receiver for at least 1 ns
/// between them, and a board may give it with a longer clock line, ps
const CLOCK_DELAY: f64 = 1_000.0;

/// What is compared, and what it may differ by
struct Rule {
    setting: &'static str,
    /// Where the default is from; `None` for a chosen value
    source: Option<&'static str>,
    /// The signals that have to match each other, one list for each comparison
    sets: Vec<Vec<usize>>,
    severity: Severity,
    /// The limit is known to hold for this bus
    sure: bool,
}

/// A line of a bus from the part that drives it to another one
struct Wire<'a> {
    line: &'a Line,
    signal: String,
    is_clock: bool,
    way: Way,
}

/// The two lines of a bus that differ most
struct Worst {
    /// By index among the wires, the longer one first
    of: [usize; 2],
    more: Difference,
    ends: [PartId; 2],
}

/// The signal a net is on its bus, as data sheets write it; empty where none is known
fn signal(cx: &Ctx, net: NetId) -> String {
    let lines = cx.interfaces().interfaces.iter().flat_map(|i| &i.lines);
    let mut own = lines.filter(|l| l.net == net);
    own.next().map(|l| l.signal.clone()).unwrap_or_default()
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

/// The bus groups of the board, and for each MIPI link its lanes with their clock
fn groups(cx: &Ctx) -> Vec<Group> {
    let fast = cx.fast_nets();
    let mut out = fast.groups.clone();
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
    let rule = |setting, source, sets, severity, sure| Rule {
        setting,
        source,
        sets,
        severity,
        sure,
    };
    match group.link {
        Link::Rgmii => {
            let data = |w: &Wire| {
                let number = ["TXD", "RXD"].iter().find_map(|s| w.signal.strip_prefix(s));
                number.is_some_and(|n| matches!(n, "0" | "1" | "2" | "3"))
            };
            // The guide is silent on the control line, and sets no limit for GMII with its eight data lines
            let gmii = has(&["TXD4", "RXD4"]);
            let control = |w: &Wire| !w.is_clock;
            vec![
                rule(
                    "rgmii",
                    source.filter(|_| !gmii),
                    vec![pick(&data)],
                    Severity::Error,
                    !gmii,
                ),
                rule("rgmii", None, vec![pick(&control)], Severity::Error, false),
                rule(
                    "rgmii_clock",
                    None,
                    with_clock(&|_| true),
                    Severity::Error,
                    false,
                ),
            ]
        }
        Link::Ddr => {
            // A memory without a strobe is an SDRAM of a single data rate, which leaves far more time
            let sure = has(&["DQS", "LDQS", "UDQS"]);
            let is_data = |w: &Wire| w.signal.starts_with("DQ") || w.signal.contains("DM");
            if wires.iter().any(|w| !w.is_clock && is_data(w)) {
                vec![rule("ddr_byte", Some(DDR), all(), Severity::Error, sure)]
            } else {
                let sets = with_clock(&|_| true);
                vec![rule("ddr_address", Some(DDR), sets, Severity::Error, sure)]
            }
        }
        Link::Sd => {
            let mut sets = vec![pick(&|w| w.signal != "CMD")];
            sets.extend(with_clock(&|w| w.signal == "CMD"));
            vec![rule("sd", source, sets, Severity::Warning, true)]
        }
        Link::Qspi => vec![rule("qspi", source, all(), Severity::Warning, true)],
        Link::Rmii => vec![rule("rmii", source, all(), Severity::Warning, true)],
        // The figure is a tenth of a bit at 2.5 Gbit/s: a slower link has more
        Link::Mipi => vec![rule("mipi", Some(MIPI), all(), Severity::Warning, false)],
        _ => Vec::new(),
    }
}

impl Rule {
    /// The two lines that surely differ by more than the limit, the worst ones of this rule
    fn broken(&self, cx: &Ctx, wires: &[Wire], ends: [PartId; 2]) -> Option<Worst> {
        let limit = cx.param(&META, self.setting);
        let mut worst: Option<Worst> = None;
        for set in &self.sets {
            let ways: Vec<Way> = set.iter().map(|i| wires[*i].way.clone()).collect();
            let Some((a, b, more)) = widest(&ways) else {
                continue;
            };
            let of = [set[a], set[b]];
            let over = if self.setting == "mipi" {
                more.least_ps().is_some_and(|ps| ps > limit)
            } else {
                let most = limit * NM_PER_MM + SLACK_NM;
                more.least_nm().is_some_and(|nm| nm > most)
            };
            let meant = self.setting == "rgmii_clock"
                && wires[of[0]].is_clock
                && more.least_ps().is_some_and(|ps| ps >= CLOCK_DELAY);
            let is_worse = worst
                .as_ref()
                .is_none_or(|w| more.least_nm() > w.more.least_nm());
            if over && !meant && is_worse {
                worst = Some(Worst { of, more, ends });
            }
        }
        worst
    }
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
/// gives both ends of RMII, and is left out.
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
        !is_clock || ends(cx, &[line]).iter().all(|part| data.contains(part))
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

fn finding(
    cx: &Ctx,
    group: &Group,
    found: &[(Line, bool)],
    wires: &[Wire],
    rule: &Rule,
    worst: &Worst,
) -> Option<Finding> {
    let b = cx.board();
    let [from, to] = worst.ends.map(|p| b.part(p).designator.as_str());
    let [long, short] = worst.of.map(|i| &wires[i]);
    let name = |wire: &Wire| b.net(wire.line.nets[0]).name.clone();
    let source = Provenance::Board {
        file: b.layout.as_ref()?.file.clone(),
    };
    let limit = cx.param(&META, rule.setting);
    let limit = if rule.setting == "mipi" {
        format!("{limit} ps")
    } else {
        length(cx, limit * NM_PER_MM)
    };
    let known = rule.sure || is_set(cx, &META, rule.setting);
    let mut out = cx
        .finding(&META)
        .nets(found.iter().flat_map(|(line, _)| &line.nets).copied())
        .related_parts(worst.ends)
        .message(format!(
            "the lines of {} differ by {} from {from} to {to}: {} is the longest and {} the shortest, more than {limit} \
             apart",
            group.name,
            apart_by(cx, &worst.more),
            name(long),
            name(short)
        ))
        .fact("longest", format!("{}, {}", name(long), size(cx, &long.way)), source.clone())
        .fact("shortest", format!("{}, {}", name(short), size(cx, &short.way)), source.clone());
    let clock = wires.iter().find(|w| w.is_clock);
    if let Some(clock) = clock.filter(|c| ![long, short].iter().any(|w| w.line == c.line)) {
        let text = format!("{}, {}", name(clock), size(cx, &clock.way));
        out = out.fact("clock", text, source);
    }
    let document = rule.source.filter(|_| !is_set(cx, &META, rule.setting));
    out = match document {
        Some(doc) => out.fact("limit", limit, Provenance::Datasheet { doc: doc.into() }),
        None => out.fact("limit", limit, cx.param_source(&META, rule.setting)),
    };
    out = out.severity(rule.severity).fix(
        "add length to the short lines; where the footprint leaves it out, state the length inside the package for each \
         pad; where the controller or the other part shifts the lines by its delay settings, waive the finding with \
         that reason",
    );
    Some(if known { out } else { out.candidate() }.build())
}

impl Check for Lay29 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each bus group the ways of its lines from the controller to each other part, and the two that differ most of
    /// those that have to match. One finding for a group: the first rule of its interface that is broken, a stated
    /// limit before a chosen one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for group in groups(cx) {
            let found = lines_of(cx, &group);
            let all: Vec<([PartId; 2], Vec<Wire>)> = couples(cx, &found)
                .into_iter()
                .map(|ends| (ends, wires(cx, board, &found, ends)))
                .collect();
            let mut best: Option<(bool, Finding, Option<f64>)> = None;
            for (ends, wires) in &all {
                for rule in rules(cx, &group, wires) {
                    let Some(worst) = rule.broken(cx, wires, *ends) else {
                        continue;
                    };
                    let known = rule.sure || is_set(cx, &META, rule.setting);
                    let nm = worst.more.least_nm();
                    let is_worse = best
                        .as_ref()
                        .is_none_or(|(k, _, last)| (known, nm) > (*k, *last));
                    let own = finding(cx, &group, &found, wires, &rule, &worst);
                    if let Some(own) = own.filter(|_| is_worse) {
                        best = Some((known, own, nm));
                    }
                }
            }
            out.extend(best.map(|(_, finding, _)| finding));
        }
        out
    }
}

inventory::submit!(Registered(&Lay29));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fingerprints;

    // RGMII TXD3 and the address line A0 are 20 mm longer, IO3 of the flash 14 mm, DQ7 3 mm, and a MIPI lane 10 mm
    // longer than its clock. The receive side of RGMII is right, and so is RMII: its clock comes from an oscillator, so
    // its length does not matter.
    #[test]
    fn buses_of_unequal_lines() {
        let wanted = [
            "LAY-29:net /CSI_CLK_P|net /CSI_D0_P",
            "LAY-29:net /M_A0|net /M_A1|net /M_A2|net /M_CK_P",
            "LAY-29:net /M_DM|net /M_DQ0|net /M_DQ1|net /M_DQ2|net /M_DQ3|net /M_DQ4|net /M_DQ5|net /M_DQ6|net /M_DQ7|\
             net /M_DQS_P",
            "LAY-29:net /QSPI_IO0|net /QSPI_IO1|net /QSPI_IO2|net /QSPI_IO3|net /QSPI_SCK",
            "LAY-29:net /RGMII_TXD0|net /RGMII_TXD1|net /RGMII_TXD2|net /RGMII_TXD3|net /RGMII_TX_CLK|net /RGMII_TX_CTL",
        ];
        assert_eq!(fingerprints(&Lay29, "lay-29_bus_lengths"), wanted);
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
