//! Checks that go quiet over a link between boards (NET-13). Each test schematic is split into two boards whose
//! cut nets meet in a pair of connectors, and the checks run on both forms. The findings that only the whole board
//! has must be the ones `linked_split.toml` lists with their cause: one more fails the test, and so does one less.
//! Findings that only the halves have do not count: the added connectors bring their own. Checks that the engine
//! runs on each board alone are left out, a half has no drawing and no layout.
//!
//! Each check runs on the schematics named after it. With [`FULL`] set every check runs on every schematic, which
//! takes minutes.

use erc_cases::{Case, cases, sources};
use erc_checks::{Check, CheckMeta, Config, Finding, Need, Report, registered, run_with};
use erc_model::system::{designator, net_name};
use erc_model::{
    Board, BoardId, BoardLink, Design, EcadPinType, Fact, Facts, Field, LabelId, LinkMap, Net,
    NetId, Part, PartFlags, PartId, PinId, PinInst, Provenance, SheetId, Subject,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The environment variable that has every check run on every schematic
const FULL: &str = "BERC_LINKED_FULL";

/// The second board's name, and with it the prefix of its names in the system
const SECOND: &str = "second-half";

/// The designator of the added connector on both boards, above any a test schematic uses
const CONNECTOR: &str = "J9001";

/// Which parts go to the second board
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Split {
    /// The parts with one or two pins: pull-ups, capacitors and series parts away from the chips they serve
    Small,
    /// Every other part with more than two pins: chips away from each other and from their small parts
    Large,
}

/// `linked_split.toml`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KnownFile {
    causes: BTreeMap<String, Cause>,
    lost: Vec<Known>,
}

/// Why findings are lost
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Cause {
    /// The linked boards rightly have another finding
    Right(String),
    /// A fault in the code it names
    Gap(String),
}

/// The findings of one check that the halves lack
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Known {
    check: String,
    /// A key of `causes`
    cause: String,
    /// How many each schematic loses
    #[serde(default)]
    small: BTreeMap<String, usize>,
    #[serde(default)]
    large: BTreeMap<String, usize>,
}

/// One schematic to split, with the checks to run and those of them to compare
struct Job {
    case: Case,
    checks: Vec<&'static dyn Check>,
    compared: BTreeSet<&'static str>,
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

/// The whole board's subjects of a finding, a drawn item with its name
type Subjects = BTreeSet<(Subject, String)>;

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
                    | Need::Board(_)
                    | Need::CurrentFills
                    | Need::ColourTheme
                    | Need::EcadProject
                    | Need::KicadReport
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
            function: None,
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

/// The project's facts with each net and source that is only on the second board under its name in the system
fn rename_items(config: &mut Config, halves: &[Half; 2]) {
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
    let sources: BTreeSet<&str> = halves[1]
        .board
        .parts
        .iter()
        .map(|p| p.designator.as_str())
        .collect();
    for state in config.states.values_mut() {
        let absent = std::mem::take(&mut state.absent).into_iter();
        let named = absent.map(|part| match sources.contains(part.as_str()) {
            true => designator(SECOND, false, &part),
            false => part,
        });
        state.absent = named.collect();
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

/// The subjects of a finding by the whole board's items; those of the added connectors are left out
fn subjects(finding: &Finding, whole: impl Fn(Subject) -> Option<Subject>) -> Subjects {
    let prefix = format!("{SECOND}/");
    let subjects = finding.subjects.iter().filter_map(|s| {
        let name = if s.kind == "item" {
            s.name.strip_prefix(&prefix).unwrap_or(&s.name)
        } else {
            ""
        };
        Some((whole(s.subject)?, name.to_owned()))
    });
    subjects.collect()
}

/// The findings of `report` as (check, subjects), once more for each overlapping check folded into one
fn told(
    report: &Report,
    whole: impl Fn(Subject) -> Option<Subject>,
) -> BTreeMap<String, Vec<Subjects>> {
    let mut out: BTreeMap<String, Vec<Subjects>> = BTreeMap::new();
    for f in findings(report) {
        let subjects = subjects(f, &whole);
        for check in std::iter::once(&f.check).chain(&f.also) {
            out.entry(check.clone()).or_default().push(subjects.clone());
        }
    }
    out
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

/// The findings only the whole board has, each with its check; `None` when the case cannot be split. A finding of the
/// halves with more subjects says it too: a half without a drawing lists the pins of two findings in one.
fn lost(job: &Job, split: Split) -> Option<Vec<(String, String)>> {
    let case = &job.case;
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
    let single =
        run_with(&job.checks, &imported.design, &opts).unwrap_or_else(|e| panic!("{name}: {e}"));
    rename_items(&mut opts.config, &halves);
    let linked =
        run_with(&job.checks, &design, &opts).unwrap_or_else(|e| panic!("{name}, split: {e}"));
    let told = told(&linked, |s| whole_subject(&halves, s));
    let kept = |check: &str, subjects: &Subjects| {
        told.get(check)
            .is_some_and(|of| of.iter().any(|t| subjects.is_subset(t)))
    };
    let gone: BTreeMap<(&str, Subjects), &Finding> = findings(&single)
        .filter(|f| job.compared.contains(f.check.as_str()))
        .map(|f| ((f.check.as_str(), subjects(f, Some)), f))
        .filter(|((check, subjects), _)| !kept(check, subjects))
        .collect();
    let line = |f: &Finding| {
        let subjects = f.subject_names().join(", ");
        let split = instead(&linked, &f.check);
        format!("{name}: {subjects}: {}\n    split: {split}", f.message)
    };
    Some(gone.values().map(|f| (f.check.clone(), line(f))).collect())
}

/// The schematics with the checks to run on them: with `full` all, else the check a schematic is named after with
/// those that may fold its findings into theirs
fn jobs(full: bool) -> Vec<Job> {
    let mut checks = registered();
    checks.retain(|c| !on_each_board(c.meta()));
    let cases = cases(&sources()).expect("the test schematics are listed");
    let job = |case: Case| {
        let id = case.id();
        let checks: Vec<&'static dyn Check> = checks
            .iter()
            .copied()
            .filter(|c| full || c.meta().id == id || c.meta().overlaps.contains(&id.as_str()))
            .collect();
        let compared: BTreeSet<&'static str> = checks
            .iter()
            .map(|c| c.meta().id)
            .filter(|c| full || *c == id)
            .collect();
        (!compared.is_empty()).then_some(Job {
            case,
            checks,
            compared,
        })
    };
    cases.into_iter().filter_map(job).collect()
}

/// [`lost`] of each job, in their order, on every core
fn all_lost(jobs: &[Job], split: Split) -> Vec<Option<Vec<(String, String)>>> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(job) = jobs.get(i) else {
                return done;
            };
            done.push((i, lost(job, split)));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut out: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|w| match w.join() {
                Ok(done) => done,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, lost)| lost).collect()
}

/// How many findings each check is known to lose on each schematic
fn known(split: Split) -> BTreeMap<(String, String), usize> {
    let file: KnownFile =
        toml::from_str(include_str!("linked_split.toml")).expect("linked_split.toml parses");
    for (name, cause) in &file.causes {
        let (Cause::Right(why) | Cause::Gap(why)) = cause;
        assert!(!why.trim().is_empty(), "cause {name} has no text");
    }
    let mut out = BTreeMap::new();
    for Known {
        check,
        cause,
        small,
        large,
    } in file.lost
    {
        assert!(
            file.causes.contains_key(&cause),
            "{check}: no cause {cause}"
        );
        let counts = match split {
            Split::Small => small,
            Split::Large => large,
        };
        for (case, count) in counts {
            let before = out.insert((check.clone(), case.clone()), count);
            assert!(before.is_none(), "{check} on {case} is listed twice");
        }
    }
    out
}

fn compare(split: Split) {
    let full = std::env::var_os(FULL).is_some();
    let known = known(split);
    let jobs = jobs(full);
    let lost = all_lost(&jobs, split);
    let compared = lost.iter().flatten().count();
    assert!(compared > 0, "no test schematic could be split");
    let mut found: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for (job, lost) in jobs.iter().zip(lost) {
        for (check, line) in lost.into_iter().flatten() {
            let key = (check, job.case.name.clone());
            found.entry(key).or_default().push(line);
        }
    }
    let mut out = String::new();
    for ((check, case), lines) in &found {
        let expected = known.get(&(check.clone(), case.clone())).copied();
        if expected == Some(lines.len()) {
            continue;
        }
        let expected = expected.unwrap_or(0);
        writeln!(
            out,
            "{check} on {case}: {} lost, {expected} known",
            lines.len()
        )
        .expect("a String takes any text");
        for line in lines {
            writeln!(out, "  {line}").expect("a String takes any text");
        }
    }
    for ((check, case), expected) in &known {
        let ran = full
            || jobs
                .iter()
                .any(|j| j.case.name == *case && j.compared.contains(check.as_str()));
        if ran && !found.contains_key(&(check.clone(), case.clone())) {
            writeln!(out, "{check} on {case}: none lost, {expected} known")
                .expect("a String takes any text");
        }
    }
    assert!(
        out.is_empty(),
        "{split:?}: of {compared} schematics split, findings only the whole board has, against linked_split.toml:\n{out}"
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
