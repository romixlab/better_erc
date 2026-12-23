//! Checks that go quiet over a link between boards (NET-13). Each test schematic is split into two boards whose
//! cut nets meet in a pair of connectors, every check runs on both forms, and a finding that only the whole board
//! has fails the test unless `linked_split.toml` allows it with a reason. Findings that only the halves have do not
//! count: the added connectors bring their own. Checks that the engine runs on each board alone are left out, a
//! half has no drawing and no layout.

use erc_cases::{Case, cases, sources};
use erc_checks::{CheckMeta, Config, Finding, Need, Report, registered, run};
use erc_model::system::net_name;
use erc_model::{
    Board, BoardId, BoardLink, Design, EcadPinType, Fact, Facts, Field, LabelId, LinkMap, Net,
    NetId, Part, PartFlags, PartId, PinId, PinInst, Provenance, SheetId, Subject,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The second board's name, and with it the prefix of its names in the system
const SECOND: &str = "second-half";

/// The designator of the added connector on both boards, above any a test schematic uses
const CONNECTOR: &str = "J9001";

/// Which parts go to the second board
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Split {
    /// The parts with one or two pins: pull-ups, capacitors and series parts away from the chips they serve
    Small,
    /// Every other part with more than two pins: chips away from each other and from their small parts
    Large,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AllowedFile {
    #[serde(default)]
    allowed: Vec<Allowed>,
}

/// A check whose findings the halves may lack
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Allowed {
    check: String,
    /// `None`: both splits
    split: Option<Split>,
    /// Empty: every case
    #[serde(default)]
    cases: Vec<String>,
    reason: String,
}

/// One half, and the whole board's item behind each of its own; the added connector and its pins come last and
/// have none
struct Half {
    board: Board,
    parts: Vec<PartId>,
    pins: Vec<PinId>,
    nets: Vec<NetId>,
    labels: Vec<LabelId>,
}

/// A finding without its board: the check and the whole board's subjects, a drawn item with its name
type Key = (String, BTreeSet<(Subject, String)>);

/// Whether the engine runs the check on each board alone, by its category, its id or the drawing data it needs
fn on_each_board(meta: &CheckMeta) -> bool {
    ["BOM", "NAME", "DRAW", "LIB", "LAY"].contains(&meta.category)
        || ["WIRE-2", "WIRE-11"].contains(&meta.id)
        || meta.needs.iter().any(|n| {
            matches!(
                n,
                Need::Drawing
                    | Need::Geometry
                    | Need::Layout
                    | Need::ColourTheme
                    | Need::EcadProject
            )
        })
}

/// For each part of `whole`, whether it goes to the second board. Parts the project file names stay: it can only
/// mean the first board's. A power symbol goes where all the components on its net are.
fn second_board(whole: &Board, split: Split, config: &Config) -> Vec<bool> {
    let mut larger = 0;
    let mut second = vec![false; whole.parts.len()];
    for (i, part) in whole.parts.iter().enumerate() {
        if !whole.is_component(PartId::from_index(i)) {
            continue;
        }
        let small = part.pins.len() <= 2;
        let moves = match split {
            Split::Small => small,
            Split::Large => {
                larger += usize::from(!small);
                !small && larger % 2 == 1
            }
        };
        let named = config.parts.contains_key(&part.designator)
            || config.connectors.contains_key(&part.designator);
        second[i] = moves && !named;
    }
    let components = second.clone();
    for (i, part) in whole.parts.iter().enumerate() {
        if !part.designator.starts_with('#') {
            continue;
        }
        let nets = part.pins.iter().filter_map(|p| whole.pin(*p).net);
        let mut neighbours = nets
            .flat_map(|n| &whole.net(n).pins)
            .map(|p| whole.pin(*p).part)
            .filter(|p| whole.is_component(*p))
            .peekable();
        second[i] = neighbours.peek().is_some() && neighbours.all(|p| components[p.index()]);
    }
    second
}

/// The nets with pins on both boards
fn cut_nets(whole: &Board, second: &[bool]) -> Vec<NetId> {
    let on = |net: &Net, side: bool| {
        net.pins
            .iter()
            .any(|p| second[whole.pin(*p).part.index()] == side)
    };
    let nets = whole.nets.iter().enumerate();
    nets.filter(|(_, n)| on(n, false) && on(n, true))
        .map(|(i, _)| NetId::from_index(i))
        .collect()
}

/// The new index of each kept item, by its old one
fn renumbered(kept: impl Iterator<Item = usize>, count: usize) -> Vec<Option<usize>> {
    let mut new = vec![None; count];
    for (to, from) in kept.enumerate() {
        new[from] = Some(to);
    }
    new
}

/// The first (`side` false) or second board of `whole`. Labels follow their net to both boards; what is on no net
/// stays on the first.
fn half(whole: &Board, second: &[bool], side: bool) -> Half {
    let here = |p: PinId| second[whole.pin(p).part.index()] == side;
    let parts: Vec<PartId> = (0..whole.parts.len())
        .filter(|i| second[*i] == side)
        .map(PartId::from_index)
        .collect();
    let pins: Vec<PinId> = (0..whole.pins.len())
        .map(PinId::from_index)
        .filter(|p| here(*p))
        .collect();
    let nets: Vec<NetId> = (0..whole.nets.len())
        .map(NetId::from_index)
        .filter(|n| {
            let pins = &whole.net(*n).pins;
            pins.iter().any(|p| here(*p)) || (pins.is_empty() && !side)
        })
        .collect();
    let new_part = renumbered(parts.iter().map(|p| p.index()), whole.parts.len());
    let new_pin = renumbered(pins.iter().map(|p| p.index()), whole.pins.len());
    let new_net = renumbered(nets.iter().map(|n| n.index()), whole.nets.len());
    let labels: Vec<LabelId> = (0..whole.labels.len())
        .map(LabelId::from_index)
        .filter(|l| match whole.label(*l).net {
            Some(n) => new_net[n.index()].is_some(),
            None => !side,
        })
        .collect();
    let new_label = renumbered(labels.iter().map(|l| l.index()), whole.labels.len());
    let pin_id = |p: &PinId| new_pin[p.index()].map(PinId::from_index);
    let net_id = |n: NetId| new_net[n.index()].map(NetId::from_index);

    let mut board = Board {
        name: if side {
            SECOND.into()
        } else {
            whole.name.clone()
        },
        source: whole.source.clone(),
        sheets: whole.sheets.clone(),
        symbols: whole.symbols.clone(),
        variants: whole.variants.clone(),
        net_classes: whole.net_classes.clone(),
        settings: whole.settings.clone(),
        ..Board::default()
    };
    for id in &parts {
        let mut part = whole.part(*id).clone();
        part.pins = part.pins.iter().filter_map(pin_id).collect();
        board.parts.push(part);
    }
    for id in &pins {
        let mut pin = whole.pin(*id).clone();
        pin.part = PartId::from_index(new_part[pin.part.index()].expect("its pin is here"));
        pin.net = pin.net.and_then(net_id);
        board.pins.push(pin);
    }
    for id in &nets {
        let mut net = whole.net(*id).clone();
        net.pins = net.pins.iter().filter_map(pin_id).collect();
        let labels = net.labels.iter();
        net.labels = labels
            .filter_map(|l| new_label[l.index()].map(LabelId::from_index))
            .collect();
        board.nets.push(net);
    }
    for id in &labels {
        let mut label = whole.label(*id).clone();
        label.net = label.net.and_then(net_id);
        board.labels.push(label);
    }
    for flag in &whole.no_connects {
        if flag.pin.map_or(!side, here) {
            let mut flag = flag.clone();
            flag.pin = flag.pin.as_ref().and_then(pin_id);
            board.no_connects.push(flag);
        }
    }
    Half {
        board,
        parts,
        pins,
        nets,
        labels,
    }
}

/// Adds the connector that carries the `cut` nets, pin n the n-th of them; its id
fn add_connector(half: &mut Half, cut: &[NetId]) -> PartId {
    let source = || Provenance::Manual {
        who: "linked_split".into(),
    };
    let id = PartId::from_index(half.board.parts.len());
    let kind = format!("Conn_01x{:02}", cut.len());
    let mut pins = Vec::new();
    for (i, whole_net) in cut.iter().enumerate() {
        let at = half.nets.iter().position(|n| n == whole_net);
        let net = at.expect("a cut net is on both boards");
        let pin = PinId::from_index(half.board.pins.len());
        half.board.pins.push(PinInst {
            part: id,
            number: (i + 1).to_string(),
            name: format!("Pin_{}", i + 1),
            unit: 1,
            etype: Facts::one(Fact::new(EcadPinType::Passive, source())),
            hidden: false,
            net: Some(NetId::from_index(net)),
            no_connect: false,
            alt: None,
        });
        half.board.nets[net].pins.push(pin);
        pins.push(pin);
    }
    half.board.parts.push(Part {
        designator: CONNECTOR.into(),
        symbol: None,
        lib_id: format!("Connector_Generic:{kind}"),
        sheet: SheetId(0),
        units: Vec::new(),
        fields: vec![Field::new("Value", Fact::new(kind, source()))],
        blank_fields: Vec::new(),
        value: Facts::default(),
        flags: PartFlags::default(),
        variants: Vec::new(),
        pins,
        ties: Vec::new(),
    });
    id
}

/// The two halves of `whole`, linked; `None` when the split leaves a board without components or cuts no net
fn halves(whole: &Board, split: Split, config: &Config) -> Option<([Half; 2], Design)> {
    let second = second_board(whole, split, config);
    let populated = |side: bool| {
        (0..second.len()).any(|i| second[i] == side && whole.is_component(PartId::from_index(i)))
    };
    let cut = cut_nets(whole, &second);
    if cut.is_empty() || !populated(false) || !populated(true) {
        return None;
    }
    let mut halves = [false, true].map(|side| half(whole, &second, side));
    let [a, b] = halves.each_mut().map(|h| add_connector(h, &cut));
    let design = Design {
        boards: halves.iter().map(|h| h.board.clone()).collect(),
        links: vec![BoardLink {
            a: (BoardId(0), a),
            b: (BoardId(1), b),
            map: LinkMap::ByNumber,
            source: Provenance::Manual {
                who: "linked_split".into(),
            },
        }],
    };
    Some((halves, design))
}

/// The project's facts with each net that is only on the second board under its name in the system
fn rename_nets(config: &mut Config, halves: &[Half; 2]) {
    let [first, second] = halves.each_ref().map(|h| {
        h.board
            .nets
            .iter()
            .map(|n| n.name.as_str())
            .collect::<BTreeSet<_>>()
    });
    let renamed = |name: String| {
        if second.contains(name.as_str()) && !first.contains(name.as_str()) {
            net_name(SECOND, false, &name)
        } else {
            name
        }
    };
    let nets = std::mem::take(&mut config.nets);
    config.nets = nets.into_iter().map(|(n, f)| (renamed(n), f)).collect();
    for state in config.power_states.values_mut() {
        let off = std::mem::take(&mut state.off);
        state.off = off.into_iter().map(renamed).collect();
        let voltages = std::mem::take(&mut state.voltages);
        state.voltages = voltages.into_iter().map(|(n, v)| (renamed(n), v)).collect();
    }
}

/// The whole board's item behind a half's; `None` for the added connector and its pins
fn whole_subject(halves: &[Half; 2], subject: Subject) -> Option<Subject> {
    let board = BoardId(0);
    let half = &halves[subject.board().index()];
    Some(match subject {
        Subject::Board(_) => Subject::Board(board),
        Subject::Part(_, p) => Subject::Part(board, *half.parts.get(p.index())?),
        Subject::Pin(_, p) => Subject::Pin(board, *half.pins.get(p.index())?),
        Subject::Net(_, n) => Subject::Net(board, *half.nets.get(n.index())?),
        Subject::Label(_, l) => Subject::Label(board, *half.labels.get(l.index())?),
        // Both halves keep every sheet
        Subject::Sheet(_, s) => Subject::Sheet(board, s),
        Subject::Pad(..) => return None,
    })
}

fn key(finding: &Finding, whole: impl Fn(Subject) -> Option<Subject>) -> Key {
    let subjects = finding.subjects.iter().filter_map(|s| {
        let name = if s.kind == "item" {
            s.name.as_str()
        } else {
            ""
        };
        Some((whole(s.subject)?, name.to_owned()))
    });
    (finding.check.clone(), subjects.collect())
}

fn findings(report: &Report) -> impl Iterator<Item = &Finding> {
    report.findings.iter().chain(&report.candidates)
}

/// What the halves say of a check that lost a finding, to tell a renamed subject from a silent check
fn instead(split: &Report, check: &str) -> String {
    if let Some(n) = split.not_run().find(|n| n.check == check) {
        return format!("did not run: {}", n.need);
    }
    let others: Vec<String> = findings(split)
        .filter(|f| f.check == check)
        .map(|f| f.subject_names().join(", "))
        .collect();
    if others.is_empty() {
        "nothing".into()
    } else {
        others.join(" | ")
    }
}

/// The findings only the whole board has, each with its check; `None` when the case cannot be split
fn lost(case: &Case, split: Split, alone: &BTreeSet<&str>) -> Option<Vec<(String, String)>> {
    let name = &case.name;
    let imported = case.import().unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut opts = case.options().unwrap_or_else(|e| panic!("{name}: {e}"));
    let [whole] = &imported.design.boards[..] else {
        return None;
    };
    // Boards of its own already: the case is about a link
    if !opts.config.linked.is_empty() || !opts.config.positions.is_empty() {
        return None;
    }
    let (halves, design) = halves(whole, split, &opts.config)?;
    let single = run(&imported.design, &opts).unwrap_or_else(|e| panic!("{name}: {e}"));
    rename_nets(&mut opts.config, &halves);
    let linked = run(&design, &opts).unwrap_or_else(|e| panic!("{name}, split: {e}"));
    let kept: BTreeSet<Key> = findings(&linked)
        .map(|f| key(f, |s| whole_subject(&halves, s)))
        .collect();
    let gone: BTreeMap<Key, &Finding> = findings(&single)
        .filter(|f| !alone.contains(f.check.as_str()))
        .map(|f| (key(f, Some), f))
        .filter(|(k, _)| !kept.contains(k))
        .collect();
    let line = |f: &Finding| {
        let subjects = f.subject_names().join(", ");
        let split = instead(&linked, &f.check);
        format!("{name}: {subjects}: {}\n    split: {split}", f.message)
    };
    Some(gone.values().map(|f| (f.check.clone(), line(f))).collect())
}

fn compare(split: Split) {
    let file: AllowedFile =
        toml::from_str(include_str!("linked_split.toml")).expect("linked_split.toml parses");
    let allowed: Vec<&Allowed> = file
        .allowed
        .iter()
        .filter(|a| a.split.is_none_or(|s| s == split))
        .collect();
    let checks = registered();
    let alone: BTreeSet<&str> = checks
        .iter()
        .map(|c| c.meta())
        .filter(|m| on_each_board(m))
        .map(|m| m.id)
        .collect();
    let mut by_check: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut compared = 0;
    for case in cases(&sources()).expect("the test schematics are listed") {
        let Some(lost) = lost(&case, split, &alone) else {
            continue;
        };
        compared += 1;
        for (check, line) in lost {
            let entry = allowed.iter().position(|a| {
                a.check == check && (a.cases.is_empty() || a.cases.contains(&case.name))
            });
            match entry {
                Some(i) => {
                    used.insert(i);
                }
                None => by_check.entry(check).or_default().push(line),
            }
        }
    }
    assert!(compared > 0, "no test schematic could be split");
    let mut out = String::new();
    for (check, lines) in &by_check {
        writeln!(out, "{check} ({})", lines.len()).expect("a String takes any text");
        for line in lines {
            writeln!(out, "  {line}").expect("a String takes any text");
        }
    }
    for (i, a) in allowed.iter().enumerate() {
        if a.reason.trim().is_empty() {
            writeln!(out, "{}: allowed without a reason", a.check)
                .expect("a String takes any text");
        }
        // An entry for both splits may be needed by the other one only
        if a.split.is_some() && !used.contains(&i) {
            writeln!(out, "{}: allowed, but nothing is lost", a.check)
                .expect("a String takes any text");
        }
    }
    assert!(
        out.is_empty(),
        "{split:?}: of {compared} schematics split, findings only the whole board has:\n{out}"
    );
}

#[test]
fn small_parts_on_a_linked_board_keep_the_findings() {
    compare(Split::Small);
}

#[test]
fn larger_parts_on_a_linked_board_keep_the_findings() {
    compare(Split::Large);
}
