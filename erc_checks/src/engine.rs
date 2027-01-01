//! A run: work out what data each board has, run every check whose needs are there (in parallel, over one
//! shared context per board), report the others as not run with what would enable them, fold overlapping
//! findings and those with one [cause](crate::cause), order the result.

use crate::board_facts;
use crate::catalogue::{catalogue, needs_text, order_key};
use crate::cause;
use crate::ctx::{Availability, Config, Ctx};
use crate::finding::{Confidence, Finding, NotRun, sorted_names};
use crate::kicad_report::KicadReports;
use crate::libraries::Libraries;
use crate::link::names;
use crate::link::own::{self, Alone};
use crate::link::settings::{Joint, Settings};
use crate::meta::{Check, Need, Scope, Severity, registered};
use crate::project_file::{StateDef, states};
use crate::report::{BoardSummary, CheckStatus, Note, OwnCounts, Report, Status, Summary, Timing};
use crate::short_id;
use crate::states::{ALL_ON, LinkedBoards, Named, OFF, SwitchKeyError, SwitchSet, describe};
use crate::text::without_links;
use erc_model::system::{self, System, SystemMap};
use erc_model::{BoardId, Design, Imported, NoteKind};
use erc_parts::PartsLock;
use rayon::prelude::*;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::Instant;

/// What to run
#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    /// The variant to check, by name; `None` for the base design
    pub variant: Option<String>,
    /// Only these check ids or categories (`I2C-3`, `BOM`); empty for all. A `#id` entry keeps only the findings
    /// whose id starts with it ([`crate::short_id`]), and selects no check
    pub only: Vec<String>,
    /// Only the findings that hold in this state of the product (NET-29): one name, or the switches that are changed
    /// ([`crate::states::SwitchKey`] as text), which the run then lists as a state too; empty: those of every state
    pub state: Vec<String>,
    pub config: Config,
    /// The project's parts snapshot (CFG-9)
    pub parts: Option<Arc<PartsLock>>,
    /// The libraries behind the design's own boards, when they are to be read ([`crate::libraries`])
    pub libraries: Option<Arc<dyn Libraries>>,
    /// What KiCad's own ERC and DRC said of the design ([`crate::kicad_report`]), when a report is there
    pub kicad_reports: Option<Arc<KicadReports>>,
}

/// The kind of the notes on named states
const STATES_NOTE: &str = "states";

/// The kind of the notes on facts about a board that its design contradicts
pub(crate) const FACTS_NOTE: &str = "facts";

/// Why a run could not start
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// No board of the design has this variant
    UnknownVariant(String),
    /// Neither a registered check id nor a category
    UnknownCheck(String),
    /// The state asked for is neither listed nor made of switches
    UnknownState { name: String, known: Vec<String> },
    /// What the switches asked for name that the design does not have
    UnknownSwitches(Vec<String>),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::UnknownVariant(v) => write!(f, "no variant {v}"),
            RunError::UnknownCheck(c) => write!(f, "no check or category {c}"),
            RunError::UnknownState { name, known } => write!(
                f,
                "no state {name}; the states: {}. Switches go as board:NAME, source:DESIGNATOR, supply:RAIL",
                known.join(", ")
            ),
            RunError::UnknownSwitches(messages) => write!(f, "--state: {}", messages.join("; ")),
        }
    }
}

impl std::error::Error for RunError {}

/// The state that [`RunOptions::state`] asks for
struct Asked {
    name: String,
    /// Whether every project has it, or the project file names it
    is_listed: bool,
}

impl Asked {
    /// The state, and the options with it listed when it is one by its switches
    fn of(opts: &RunOptions) -> Result<(Option<Asked>, Cow<'_, RunOptions>), RunError> {
        let listed = &opts.config.states;
        let is_listed = |name: &str| [OFF, ALL_ON].contains(&name) || listed.contains_key(name);
        let named = match opts.state.as_slice() {
            [] => return Ok((None, Cow::Borrowed(opts))),
            [one] if is_listed(one) => Some(one),
            _ => None,
        };
        if let Some(name) = named {
            let name = name.clone();
            let is_listed = true;
            return Ok((Some(Asked { name, is_listed }), Cow::Borrowed(opts)));
        }
        let mut switches = SwitchSet::new();
        for text in &opts.state {
            let key = text.parse().map_err(|_: SwitchKeyError| {
                let own = [OFF, ALL_ON].map(str::to_owned).into_iter();
                RunError::UnknownState {
                    name: text.clone(),
                    known: own.chain(listed.keys().cloned()).collect(),
                }
            })?;
            switches.insert(key);
        }
        let name = describe(&switches);
        let mut opts = opts.clone();
        let states = &mut opts.config.states;
        states.insert(name.clone(), StateDef::of(&switches));
        let is_listed = false;
        Ok((Some(Asked { name, is_listed }), Cow::Owned(opts)))
    }

    /// Refuses switches the design does not have; what a listed state says wrong is a note
    fn check(&self, states: &[Named]) -> Result<(), RunError> {
        let own = states.iter().find(|state| state.name == self.name);
        match own {
            Some(own) if !self.is_listed && !own.unknown.is_empty() => {
                Err(RunError::UnknownSwitches(own.unknown.clone()))
            }
            _ => Ok(()),
        }
    }

    /// The boards that are not there in the state
    fn gone(&self, analysed: &Analysed, states: &[Named]) -> BTreeSet<BoardId> {
        let own = states.iter().find(|state| state.name == self.name);
        let (Some(own), Some((_, cx))) = (own, &analysed.system) else {
            return BTreeSet::new();
        };
        let names = cx.switchboard().gone(&own.changed);
        let boards = (0..analysed.design.boards.len()).map(BoardId::from_index);
        boards
            .filter(|b| names.contains(&analysed.design.board(*b).name))
            .collect()
    }

    /// Whether a finding holds in the state without the boards of `gone`. One about a board that is not there does
    /// not, unless the run without the board has it too.
    fn has(&self, f: &Finding, gone: &BTreeSet<BoardId>) -> bool {
        let is_gone = |s: &crate::SubjectRef| gone.contains(&s.subject.board());
        match f.states.is_empty() {
            true => !f.subjects.iter().any(is_gone),
            false => f.states.contains(&self.name),
        }
    }
}

/// The analyses of a design: the ones its checks read, each done once, and the others on first use
pub struct Analysed<'d> {
    /// The design as the checks see it: with its linked boards, needles and internals
    pub design: &'d Design,
    /// Each board by itself, in the design's order
    pub boards: Vec<Ctx<'d>>,
    /// The linked boards as one, with the way back to them; `None` without links
    pub system: Option<(&'d SystemMap, Ctx<'d>)>,
    pub opts: &'d RunOptions,
}

impl<'d> Analysed<'d> {
    /// `system` is `design` flattened; the first `own_boards` are the design's, the others linked to it
    fn new(
        design: &'d Design,
        system: Option<&'d System>,
        own_boards: usize,
        settings: &'d Settings<'d>,
        joint: Option<&'d Joint>,
        opts: &'d RunOptions,
    ) -> Self {
        let boards = design.boards.iter().enumerate().map(|(bi, board)| {
            let variant = opts.variant.as_ref().and_then(|v| board.variant_by_name(v));
            let own = &settings.boards[bi];
            Ctx::new(design, BoardId::from_index(bi), variant, &own.config)
                .with_parts(own.parts.as_deref())
                .with_boards(&settings.boards)
                // A linked board has a project directory, and libraries, of its own
                .with_libraries(opts.libraries.as_deref().filter(|_| bi < own_boards))
                // So are the reports of KiCad's checks
                .with_kicad_reports(opts.kicad_reports.as_deref().filter(|_| bi < own_boards))
        });
        Self {
            design,
            boards: boards.collect(),
            system: system.zip(joint).map(|(sys, joint)| {
                let linked = LinkedBoards::attached(design);
                (&sys.map, system_context(sys, joint, linked, opts))
            }),
            opts,
        }
    }
}

/// The context of the linked boards as one
fn system_context<'d>(
    sys: &'d System,
    joint: &'d Joint,
    linked: LinkedBoards<'d>,
    opts: &RunOptions,
) -> Ctx<'d> {
    let flat = &sys.design.boards[0];
    let variant = opts.variant.as_ref().and_then(|v| flat.variant_by_name(v));
    Ctx::new(&sys.design, BoardId(0), variant, &joint.config)
        .with_parts(joint.parts.as_deref())
        .with_part_data(joint.part_data.clone())
        .with_linked(linked)
}

/// What `keep` takes of the analyses of an applied design without the linked boards of `gone` (NET-29): the boards that
/// are left, joined as one
pub fn analyse_without<T>(
    design: &Design,
    gone: &BTreeSet<String>,
    opts: &RunOptions,
    keep: impl FnOnce(&SystemMap, &Ctx) -> T,
) -> T {
    let sys = without(design, gone);
    let settings = Settings::new(design, Some(&sys.map), opts);
    let joint = settings.joint(&sys.map, opts);
    keep(
        &sys.map,
        &detached_context(&sys, &joint, design, gone, opts),
    )
}

fn without(design: &Design, gone: &BTreeSet<String>) -> System {
    let boards: BTreeSet<&str> = gone.iter().map(String::as_str).collect();
    system::flatten(&system::detach(design, &boards))
}

/// The context of `sys`, which is `design` [`without`] the boards of `gone`
fn detached_context<'d>(
    sys: &'d System,
    joint: &'d Joint,
    design: &'d Design,
    gone: &BTreeSet<String>,
    opts: &RunOptions,
) -> Ctx<'d> {
    let linked = LinkedBoards {
        design,
        detached: gone.clone(),
    };
    system_context(sys, joint, linked, opts)
}

/// Boards joined through connectors: the electrical checks run once on the system as one board (NET-13)
fn joined(design: &Design) -> Option<System> {
    (!design.links.is_empty()).then(|| erc_model::system::flatten(design))
}

/// The design as the checks see it in `variant`: with the linked boards, the internals and the pin functions the
/// project file states, and the pin names only the part database has; and the notes on what of them could not be used
pub fn applied<'d>(
    design: &'d Design,
    config: &Config,
    variant: Option<&str>,
) -> (Cow<'d, Design>, Vec<Note>) {
    let mut notes = Vec::new();
    let mut note = |kind: &str, messages: Vec<String>| {
        notes.extend(messages.into_iter().map(|message| Note {
            kind: kind.to_owned(),
            at: String::new(),
            message,
        }));
    };
    let (design, messages) = then(Cow::Borrowed(design), |d| crate::link::apply(d, config));
    note("link", messages);
    let (design, messages) = then(design, |d| crate::needles::apply(d, config));
    note("link", messages);
    let (design, messages) = then(design, |d| crate::internals::apply(d, config));
    note("internals", messages);
    let (design, messages) = then(design, |d| crate::pin_functions::apply(d, config, variant));
    note("functions", messages);
    let (design, _) = then(design, |d| {
        (crate::pin_names::apply(d, config, variant), Vec::new())
    });
    (design, notes)
}

/// The design after `step`, which borrows a design it leaves alone, with the step's messages
fn then<'d>(
    design: Cow<'d, Design>,
    step: impl for<'a> FnOnce(&'a Design) -> (Cow<'a, Design>, Vec<String>),
) -> (Cow<'d, Design>, Vec<String>) {
    let (after, messages) = step(&design);
    let changed = match after {
        Cow::Owned(changed) => Some(changed),
        Cow::Borrowed(_) => None,
    };
    (changed.map_or(design, Cow::Owned), messages)
}

/// Runs every registered check on `design`
pub fn run(design: &Design, opts: &RunOptions) -> Result<Report, RunError> {
    run_with(&registered(), design, opts)
}

/// Runs every registered check on an import, with the import's notes in the report
pub fn run_imported(imported: &Imported, opts: &RunOptions) -> Result<Report, RunError> {
    run_analysed(imported, opts, |_| ()).map(|(report, ())| report)
}

/// [`run_imported`], with what `keep` takes of the run's analyses, for a caller that shows them beside the findings
///
/// # Errors
///
/// The run could not start; `keep` is not called then ([`analyse`] gives the analyses without a run).
pub fn run_analysed<T>(
    imported: &Imported,
    opts: &RunOptions,
    keep: impl FnOnce(&Analysed) -> T,
) -> Result<(Report, T), RunError> {
    let (mut report, kept) = run_keeping(&registered(), &imported.design, opts, keep)?;
    let notes = imported.notes.iter().map(|n| Note {
        kind: "import".into(),
        at: format!("{}: {}", n.file, n.at),
        message: format!(
            "{}: {}",
            match n.kind {
                NoteKind::Unknown => "unknown",
                NoteKind::Missing => "missing",
                NoteKind::Invalid => "invalid",
                NoteKind::Ignored => "ignored",
                NoteKind::Conflict => "conflict",
            },
            n.message
        ),
    });
    report.notes.splice(0..0, notes);
    Ok((report, kept))
}

/// What `keep` takes of the analyses of a design no check runs on; a variant that no board has is the base design
pub fn analyse<T>(design: &Design, opts: &RunOptions, keep: impl FnOnce(&Analysed) -> T) -> T {
    let (applied, _) = applied(design, &opts.config, opts.variant.as_deref());
    let system = joined(&applied);
    let map = system.as_ref().map(|sys| &sys.map);
    let settings = Settings::new(&applied, map, opts);
    let joint = map.map(|map| settings.joint(map, opts));
    let analysed = Analysed::new(
        &applied,
        system.as_ref(),
        design.boards.len(),
        &settings,
        joint.as_ref(),
        opts,
    );
    keep(&analysed)
}

/// The outcome of one check over all boards
#[derive(Default)]
struct Outcome {
    ran: bool,
    findings: Vec<Finding>,
    micros: u64,
    not_run: Option<NotRun>,
}

/// Runs `checks` on `design`
pub fn run_with(
    checks: &[&'static dyn Check],
    design: &Design,
    opts: &RunOptions,
) -> Result<Report, RunError> {
    run_keeping(checks, design, opts, |_| ()).map(|(report, ())| report)
}

/// Runs `checks` on `design` and lets `keep` take what it wants of the analyses
fn run_keeping<T>(
    checks: &[&'static dyn Check],
    design: &Design,
    opts: &RunOptions,
    keep: impl FnOnce(&Analysed) -> T,
) -> Result<(Report, T), RunError> {
    let start = Instant::now();
    let (state, opts) = Asked::of(opts)?;
    let opts = &*opts;
    let selected = select(checks, opts)?;
    // Boards linked to the design come after its own
    let own_boards = design.boards.len();
    let (design, mut notes) = applied(design, &opts.config, opts.variant.as_deref());
    let design = &*design;
    if let Some(v) = &opts.variant
        && design.boards.iter().all(|b| b.variant_by_name(v).is_none())
    {
        return Err(RunError::UnknownVariant(v.clone()));
    }

    let mut outcomes: BTreeMap<&'static str, Outcome> = selected
        .iter()
        .map(|c| {
            (
                c.meta().id,
                Outcome {
                    ran: false,
                    findings: Vec::new(),
                    micros: 0,
                    not_run: None,
                },
            )
        })
        .collect();
    let checks_start = Instant::now();
    let system = joined(design);
    let map = system.as_ref().map(|sys| &sys.map);
    let settings = Settings::new(design, map, opts);
    let joint = map.map(|map| settings.joint(map, opts));
    let stated = joint.iter().flat_map(|joint| &joint.notes);
    notes.extend(stated.map(|message| Note {
        kind: "link".to_owned(),
        at: String::new(),
        message: message.clone(),
    }));
    let analysed = Analysed::new(
        design,
        system.as_ref(),
        own_boards,
        &settings,
        joint.as_ref(),
        opts,
    );
    run_boards(
        &selected,
        &analysed,
        system.as_ref(),
        &settings,
        opts,
        &mut outcomes,
        &mut notes,
    );
    notes.extend(analysed.boards.iter().flat_map(fact_notes));
    let named = named_states(&analysed, opts);
    notes.extend(state_notes(&named));
    let gone = state.as_ref().map(|state| state.gone(&analysed, &named));
    let gone = gone.unwrap_or_default();
    if let Some(state) = &state {
        state.check(&named)?;
    }
    let checks_micros = checks_start.elapsed().as_micros() as u64;
    crate::link::locate::add_host_locations(
        design,
        outcomes.values_mut().flat_map(|o| o.findings.iter_mut()),
    );

    let mut all: Vec<Finding> = Vec::new();
    let mut statuses = Vec::new();
    let mut status_of = |o: &mut Outcome| match o.not_run.take() {
        Some(n) if !o.ran => Status::NotRun(n),
        _ => {
            all.append(&mut o.findings);
            Status::Ran {
                findings: 0,
                micros: o.micros,
            }
        }
    };
    for e in &catalogue().entries {
        let status = match outcomes.remove(e.id.as_str()) {
            Some(mut o) => status_of(&mut o),
            // Registered, not selected for this run
            None if checks.iter().any(|c| c.meta().id == e.id) => continue,
            None => Status::Planned,
        };
        statuses.push(CheckStatus {
            id: e.id.clone(),
            title: e.title.clone(),
            severity: e.severity,
            tier: e.tier,
            status,
        });
    }
    // Checks outside the catalogue (the catalogue sync test keeps the registry free of them; tests run their own)
    for (id, mut o) in outcomes {
        let meta = checks
            .iter()
            .find(|c| c.meta().id == id)
            .expect("selected")
            .meta();
        statuses.push(CheckStatus {
            id: id.to_string(),
            title: String::new(),
            severity: meta.severity,
            tier: meta.tier,
            status: status_of(&mut o),
        });
    }
    let mut all = fold_overlaps(checks, all);
    // Ids among every finding of the run, before a waiver or a `#id` selector leaves any out
    short_id::assign(all.iter_mut());
    let (mut candidates, mut findings): (Vec<Finding>, Vec<Finding>) = all
        .into_iter()
        .partition(|f| f.confidence == Confidence::Candidate);
    let wanted: Vec<&String> = opts.only.iter().filter(|o| short_id::is_query(o)).collect();
    if !wanted.is_empty() {
        let picked = |f: &Finding| wanted.iter().any(|q| short_id::matches(f, q));
        // A finding brings the consequences folded under it
        cause::fold(&mut findings);
        let causes: Vec<Finding> = findings.iter().filter(|f| picked(f)).cloned().collect();
        findings.retain(|f| picked(f) || causes.iter().any(|c| f.is_folded_into(c)));
        candidates.retain(picked);
    }
    if let Some(state) = &state {
        findings.retain(|f| state.has(f, &gone));
        candidates.retain(|f| state.has(f, &gone));
    }
    for s in &mut statuses {
        if let Status::Ran { findings: n, .. } = &mut s.status {
            let all = findings.iter().chain(&candidates);
            *n = all.filter(|f| f.check == s.id && !f.linked_own).count();
        }
    }
    sort(&mut candidates);

    let count = |of: fn(&Status) -> bool| statuses.iter().filter(|s| of(&s.status)).count();
    let summary = Summary {
        boards: design.boards.iter().map(board_summary).collect(),
        variant: opts.variant.clone(),
        candidates: candidates.iter().filter(|f| !f.linked_own).count(),
        ran: count(|s| matches!(s, Status::Ran { .. })),
        not_run: count(|s| matches!(s, Status::NotRun(_))),
        planned: count(|s| matches!(s, Status::Planned)),
        ..Summary::default()
    };
    let mut report = Report {
        schema: crate::report::SCHEMA_VERSION,
        tool: format!("better_erc {}", env!("CARGO_PKG_VERSION")),
        summary,
        checks: statuses,
        findings,
        candidates,
        notes,
        timing: Timing {
            checks_micros,
            total_micros: 0,
        },
        baseline: None,
        waivers: Vec::new(),
        needles: crate::needles::tables(design, &opts.config),
    };
    settle(&mut report);
    report.timing.total_micros = start.elapsed().as_micros() as u64;
    Ok((report, keep(&analysed)))
}

/// Folds the findings under their causes, orders them and counts them; again after waivers changed what is a cause
pub(crate) fn settle(report: &mut Report) {
    cause::fold(&mut report.findings);
    sort(&mut report.findings);
    let findings = &report.findings;
    let count = |s: Severity| {
        let shown = findings
            .iter()
            .filter(|f| !f.linked_own && !f.waived() && f.folded_into.is_none());
        shown.filter(|f| f.severity == s).count()
    };
    let s = &mut report.summary;
    for board in &mut s.boards {
        board.own = OwnCounts::of(findings.iter().filter(|f| f.board == board.name));
    }
    s.errors = count(Severity::Error);
    s.warnings = count(Severity::Warning);
    s.suggestions = count(Severity::Suggestion);
    s.infos = count(Severity::Info);
    let of_host = || findings.iter().filter(|f| !f.linked_own);
    s.waived = of_host().filter(|f| f.waived()).count();
    let folded = of_host().filter(|f| f.folded_into.is_some());
    let (repeats, consequences): (Vec<_>, Vec<_>) =
        folded.filter(|f| !f.waived()).partition(|f| f.repeats());
    s.toned_down = board_facts::count(of_host().filter(|f| !f.waived()));
    s.repeats = repeats.len();
    s.folded = consequences.len();
}

/// Runs `selected` on each board; with boards joined through connectors, the electrical checks run once on `system`,
/// the boards as one, and their findings map back to the boards' items (NET-13)
fn run_boards(
    selected: &[&'static dyn Check],
    analysed: &Analysed,
    system: Option<&System>,
    settings: &Settings,
    opts: &RunOptions,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) {
    let design = analysed.design;
    let alone = Alone::run(selected, design, opts);
    for (bi, cx) in analysed.boards.iter().enumerate() {
        // A system check runs once, on the first board's context
        let here: Vec<&'static dyn Check> = selected
            .iter()
            .copied()
            .filter(|c| match system {
                Some(_) => on_each_board(c.meta()) || (bi == 0 && on_links(c.meta())),
                None => c.meta().scope == Scope::Board || bi == 0,
            })
            .collect();
        let mut found = pass(cx, &here, &cx.board().name, outcomes, notes);
        for (_, findings, _) in &mut found {
            for f in findings.iter_mut() {
                own::identify(f, design, cx.board_id, opts);
            }
            alone.mark(findings);
        }
        add(outcomes, found);
    }
    if let (Some(sys), Some((_, cx))) = (system, &analysed.system) {
        let here: Vec<&'static dyn Check> = selected
            .iter()
            .copied()
            .filter(|c| !on_each_board(c.meta()) && !on_links(c.meta()))
            .collect();
        let boards = names::Boards {
            design,
            config: &opts.config,
            each: &analysed.boards,
        };
        let mut found = flat_pass(&here, sys, cx, &boards, outcomes, notes);
        add_orientations(&here, &boards, settings, opts, &mut found);
        add_detached(&here, &boards, cx, settings, opts, &mut found);
        for (_, findings, _) in &mut found {
            alone.mark(findings);
        }
        add(outcomes, found);
    }
}

/// Runs `checks` on the flattened system in its context and maps their findings back to the boards' items
fn flat_pass(
    checks: &[&'static dyn Check],
    sys: &System,
    cx: &Ctx,
    boards: &names::Boards,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) -> Found {
    let mut found = pass(cx, checks, &cx.board().name, outcomes, notes);
    for (_, findings, _) in &mut found {
        for f in findings {
            names::map_back(f, &sys.map, boards);
        }
    }
    found
}

/// The findings of the flattened system with each link that mates more than one way (a Type-C plug, an unkeyed
/// header) turned to its other orientations, one link at a time, added to `found` where the system as drawn does
/// not have them; their message names the orientation
fn add_orientations(
    checks: &[&'static dyn Check],
    boards: &names::Boards,
    settings: &Settings,
    opts: &RunOptions,
    found: &mut Found,
) {
    let design = boards.design;
    let key = |id: &str, f: &Finding| {
        let subjects: Vec<_> = f.subjects.iter().map(|s| s.subject).collect();
        (id.to_owned(), subjects)
    };
    let mut seen: BTreeSet<(String, Vec<erc_model::Subject>)> = found
        .iter()
        .flat_map(|(id, fs, _)| fs.iter().map(move |f| key(id, f)))
        .collect();
    for (li, link) in design.links.iter().enumerate() {
        for o in 1..link.orientations() {
            let mut orientations = vec![0; design.links.len()];
            orientations[li] = o;
            let sys = erc_model::system::flatten_oriented(design, &orientations);
            // Coverage, not-run reasons and notes are those of the system as drawn
            let mut scratch = checks
                .iter()
                .map(|c| (c.meta().id, Outcome::default()))
                .collect();
            let joint = settings.joint(&sys.map, opts);
            let cx = system_context(&sys, &joint, LinkedBoards::attached(design), opts);
            let notes = &mut Vec::new();
            let turned = flat_pass(checks, &sys, &cx, boards, &mut scratch, notes);
            let host = crate::link::name_of(design, link.a);
            let name = link.orientation_name(o).unwrap_or_default();
            for (id, findings, micros) in turned {
                let Some(slot) = found.iter_mut().find(|(i, _, _)| *i == id) else {
                    continue;
                };
                slot.2 += micros;
                for mut f in findings {
                    if seen.insert(key(id, &f)) {
                        f.message = format!("{} ({host}: {name})", f.message);
                        let part = crate::finding::part_ref(design, link.a);
                        if !f.subjects.iter().chain(&f.related).any(|s| *s == part) {
                            f.related.push(part);
                        }
                        slot.1.push(f);
                    }
                }
            }
        }
    }
}

/// The findings of the states with linked boards taken off (NET-29), each set of boards once, added to `found`. Every
/// check of the joined boards runs again: a line may lose what pulls, drives, terminates or feeds it. A finding that
/// the system with every board has too gets the states on top, and one that holds with everything on stays as it is
fn add_detached(
    checks: &[&'static dyn Check],
    boards: &names::Boards,
    cx: &Ctx,
    settings: &Settings,
    opts: &RunOptions,
    found: &mut Found,
) {
    if opts.config.states.is_empty() {
        return;
    }
    let design = boards.design;
    let of_circuit = checks.iter().copied().filter(|c| !on_the_whole(c.meta()));
    let checks: Vec<&'static dyn Check> = of_circuit.collect();
    let switches = cx.switchboard();
    let mut sets: BTreeMap<BTreeSet<String>, Vec<String>> = BTreeMap::new();
    for state in states::named(&opts.config, &switches) {
        let gone = switches.gone(&state.changed);
        if !gone.is_empty() {
            sets.entry(gone).or_default().push(state.name);
        }
    }
    for (gone, names) in sets {
        let sys = without(design, &gone);
        let joint = settings.joint(&sys.map, opts);
        let cx = detached_context(&sys, &joint, design, &gone, opts);
        let mut scratch = checks
            .iter()
            .map(|c| (c.meta().id, Outcome::default()))
            .collect();
        let notes = &mut Vec::new();
        let more = flat_pass(&checks, &sys, &cx, boards, &mut scratch, notes);
        for (id, findings, micros) in more {
            let Some(slot) = found.iter_mut().find(|(i, _, _)| *i == id) else {
                continue;
            };
            slot.2 += micros;
            for mut f in findings {
                if f.states.is_empty() {
                    f.states.clone_from(&names);
                }
                if slot.1.iter().any(|known| holds_all_of(known, &f)) {
                    continue;
                }
                let same = slot.1.iter_mut();
                let same = same.filter(|o| o.fingerprint == f.fingerprint && o.board == f.board);
                match same.last() {
                    None => slot.1.push(f),
                    Some(known) if known.states.is_empty() => {}
                    Some(known) => known.states.append(&mut f.states),
                }
            }
        }
    }
}

/// Whether `known` holds with everything on and names all that `f` names and more of the same kinds: a finding on every
/// part or line of one cause, which a detached board leaves with fewer of them
fn holds_all_of(known: &Finding, f: &Finding) -> bool {
    fn named(f: &Finding) -> BTreeSet<(&str, &str)> {
        let subjects = f.subjects.iter();
        subjects
            .map(|s| (s.kind.as_str(), s.name.as_str()))
            .collect()
    }
    fn kinds(f: &Finding) -> BTreeSet<&str> {
        f.subjects.iter().map(|s| s.kind.as_str()).collect()
    }
    let key = |f: &Finding| f.fingerprint[f.fingerprint_names().len()..].to_owned();
    known.states.is_empty()
        && known.board == f.board
        && key(known) == key(f)
        && kinds(known) == kinds(f)
        && named(known).is_superset(&named(f))
}

/// The named states of the project file by the switches of the design's boards
fn named_states(analysed: &Analysed, opts: &RunOptions) -> Vec<Named> {
    if opts.config.states.is_empty() {
        return Vec::new();
    }
    match &analysed.system {
        Some((_, cx)) => states::named(&opts.config, &cx.switchboard()),
        None => {
            let boards = analysed.boards.iter().map(Ctx::switchboard);
            states::named_on_all(&opts.config, boards)
        }
    }
}

/// What the named states name that no board has, and say that a board does not do, one note each
fn state_notes(named: &[Named]) -> Vec<Note> {
    let notes = named.iter().flat_map(|state| {
        let place = states::place(&state.name);
        let messages = state.unknown.iter().chain(&state.contradictions);
        messages.map(move |message| Note {
            kind: STATES_NOTE.to_owned(),
            at: String::new(),
            message: format!("{place}: {message}"),
        })
    });
    notes.collect()
}

/// The facts of one board that its design contradicts (CFG-15), one note each
fn fact_notes(cx: &Ctx) -> impl Iterator<Item = Note> + use<> {
    let at = cx.board().name.clone();
    let messages = board_facts::contradictions(cx).into_iter();
    messages.map(move |message| Note {
        kind: FACTS_NOTE.to_owned(),
        at: at.clone(),
        message,
    })
}

/// What the report says about one board
fn board_summary(b: &erc_model::Board) -> BoardSummary {
    BoardSummary {
        name: b.name.clone(),
        tool: b.source.tool.clone(),
        sheets: b.sheets.len(),
        parts: (0..b.parts.len())
            .filter(|i| b.is_component(erc_model::PartId::from_index(*i)))
            .count(),
        nets: b.nets.len(),
        variants: b.variants.iter().map(|v| v.name.clone()).collect(),
        layout: b.layout.is_some(),
        own: OwnCounts::default(),
    }
}

/// What one check found on one board, and how long it took
type Found = Vec<(&'static str, Vec<Finding>, u64)>;

/// Runs `checks` on one board's context: a check that misses a need is marked not run in `outcomes`, notes on
/// coverage and the analyses go to `notes`, the rest run in parallel
fn pass(
    cx: &Ctx,
    checks: &[&'static dyn Check],
    board: &str,
    outcomes: &mut BTreeMap<&'static str, Outcome>,
    notes: &mut Vec<Note>,
) -> Found {
    let mut avail: BTreeMap<String, Availability> = BTreeMap::new();
    let mut runnable = Vec::new();
    for c in checks {
        let mut missing = None;
        for need in c.meta().needs {
            let a = avail
                .entry(need.name())
                .or_insert_with(|| cx.availability(*need))
                .clone();
            if let Availability::Missing { why } = a {
                missing = Some((*need, why));
                break;
            }
        }
        match missing {
            Some((need, why)) => {
                let o = outcomes.get_mut(c.meta().id).expect("selected");
                o.not_run
                    .get_or_insert_with(|| not_run(c.meta().id, need, &why));
            }
            None => runnable.push(*c),
        }
    }
    cx.set_running(runnable.iter().map(|c| c.meta().id).collect());
    for (need, a) in &avail {
        if let Availability::Partial { have, of, what } = a {
            notes.push(Note {
                kind: "coverage".into(),
                at: board.to_owned(),
                message: format!("{need}: {have} of {of} parts have {what}; checks ran on those"),
            });
        }
    }
    // Here and not by the first check that asks: the STEP mesher works on the thread pool the checks run on, so
    // checks waiting for the models would keep it from finishing them
    let reads_models = |c: &&dyn Check| {
        let meta = c.meta();
        let asks = meta.needs.contains(&Need::Libraries)
            || meta
                .params
                .iter()
                .any(|p| p.name == crate::libraries::READ.name);
        asks && meta.needs.contains(&Need::Layout)
    };
    if runnable.iter().any(reads_models) {
        cx.footprint_models();
    }
    let found = runnable
        .par_iter()
        .map(|c| {
            let t = Instant::now();
            let f = c.run(cx);
            (c.meta().id, f, t.elapsed().as_micros() as u64)
        })
        .collect();
    notes.extend(cx.notes().into_iter().map(|m| Note {
        kind: "analysis".into(),
        at: board.to_owned(),
        message: m,
    }));
    found
}

/// What `checks` find in one context, without the coverage
pub(crate) fn findings_of(cx: &Ctx, checks: &[&'static dyn Check]) -> Vec<Finding> {
    let mut scratch = checks
        .iter()
        .map(|c| (c.meta().id, Outcome::default()))
        .collect();
    let found = pass(cx, checks, "", &mut scratch, &mut Vec::new());
    found.into_iter().flat_map(|(_, fs, _)| fs).collect()
}

/// What a pass found, added to the checks' outcomes
fn add(outcomes: &mut BTreeMap<&'static str, Outcome>, found: Found) {
    for (id, findings, micros) in found {
        let o = outcomes.get_mut(id).expect("selected");
        o.ran = true;
        o.findings.extend(findings);
        o.micros += micros;
    }
}

/// Whether a check reads a board as drawn, named or bought, and so runs on each board of a system, never on the
/// boards joined (NET-13): names, drawing, library, BOM and layout checks, and those that compare net names
fn on_each_board(meta: &crate::meta::CheckMeta) -> bool {
    const CATEGORIES: [&str; 5] = ["BOM", "NAME", "DRAW", "LIB", "LAY"];
    // Net names that differ only in case (WIRE-2), unnamed nets that cross sheets (WIRE-11): the names are each
    // board's own
    const CHECKS: [&str; 2] = ["WIRE-2", "WIRE-11"];
    CATEGORIES.contains(&meta.category)
        || CHECKS.contains(&meta.id)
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

/// Whether a check judges the product as it is drawn and probed, with every board attached: a net that ends at the
/// connector of a detached board is no drawing fault, and test points, debug headers and LEDs are for the whole product (NET-29). All
/// other checks run with boards detached too, those of connectors as well: a line may lose its protection with a
/// board, and a debug input its pull.
fn on_the_whole(meta: &crate::meta::CheckMeta) -> bool {
    const CATEGORIES: [&str; 3] = ["WIRE", "TEST", "DBG"];
    // The DBG checks on floating inputs: noise clocks the port once the pull has left with its board
    const FLOATING_INPUTS: [&str; 2] = ["DBG-21", "DBG-22"];
    CATEGORIES.contains(&meta.category) && !FLOATING_INPUTS.contains(&meta.id)
}

/// Whether a check reads the links between boards themselves, and so runs once on the boards as linked, never on
/// the boards joined into one, where a link's two sides are one net (CONN-13, CONN-14)
fn on_links(meta: &crate::meta::CheckMeta) -> bool {
    meta.scope == Scope::System && meta.needs.contains(&Need::MultiBoard)
}

/// The checks `opts` selects: all but the disabled ones, or the ids and categories of `only`
fn select(
    checks: &[&'static dyn Check],
    opts: &RunOptions,
) -> Result<Vec<&'static dyn Check>, RunError> {
    let only: Vec<&String> = opts
        .only
        .iter()
        .filter(|o| !short_id::is_query(o))
        .collect();
    for &o in &only {
        let known = checks
            .iter()
            .any(|c| c.meta().id == o || c.meta().category == o)
            || catalogue().categories.iter().any(|c| &c.id == o);
        if !known {
            return Err(RunError::UnknownCheck(o.clone()));
        }
    }
    Ok(checks
        .iter()
        .copied()
        .filter(|c| !opts.config.disabled.contains(c.meta().id))
        .filter(|c| {
            only.is_empty()
                || only
                    .iter()
                    .any(|o| *o == c.meta().id || *o == c.meta().category)
        })
        .collect())
}

fn not_run(id: &str, need: Need, why: &str) -> NotRun {
    let hint = match needs_text(id) {
        Some(n) => {
            // `The bus, resistor chains.` as a clause: `the bus, resistor chains`
            let n = without_links(n.trim_end_matches('.'));
            let mut chars = n.chars();
            let first = chars.next().map(|c| c.to_lowercase().collect::<String>());
            format!(
                "{why} (the check looks at: {}{})",
                first.unwrap_or_default(),
                chars.as_str()
            )
        }
        None => why.to_string(),
    };
    NotRun {
        check: id.to_string(),
        need: need.name(),
        hint,
    }
}

/// A finding of a check that overlaps another (`≈`) supersedes that one's finding on the same subjects: the other
/// is dropped and named in `also`, and the finding kept has the higher severity of the two, without the facts about the
/// board (CFG-15). So is one on subjects that the finding [covers](FindingBuilder::covers), unless it
/// is more severe.
fn fold_overlaps(checks: &[&'static dyn Check], mut all: Vec<Finding>) -> Vec<Finding> {
    let overlaps = |id: &str| -> &'static [&'static str] {
        checks
            .iter()
            .find(|c| c.meta().id == id)
            .map_or(&[], |c| c.meta().overlaps)
    };
    let keys: Vec<(String, Vec<String>)> = all
        .iter()
        .map(|f| (f.check.clone(), f.subject_names()))
        .collect();
    let mut drop = vec![false; all.len()];
    for (i, (check, subjects)) in keys.iter().enumerate() {
        for other in overlaps(check) {
            for (j, (c2, s2)) in keys.iter().enumerate() {
                if !drop[j] && c2 == other && s2 == subjects && is_beside(&all[i], &all[j]) {
                    drop[j] = true;
                    // Both say the same of the same parts, so what a fact lowered in the one that stays stays low
                    let toned_down = all[i].toned_down.as_ref();
                    let rated = toned_down.map_or(all[i].severity, |toned| toned.from);
                    if all[j].severity < rated {
                        all[i].severity = all[j].severity;
                        all[i].toned_down = all[j].toned_down.clone();
                    } else if all[i].toned_down.is_none()
                        && let Some(toned) = &all[j].toned_down
                        && toned.from < all[i].severity
                    {
                        // The other would have raised this one, had no fact lowered it
                        all[i].toned_down = Some(toned.clone());
                    }
                    add_also(&mut all[i], other);
                }
            }
        }
    }
    // After the folds on the same subjects, so that a finding dropped there covers nothing
    for (i, (check, _)) in keys.iter().enumerate() {
        let covers: BTreeSet<Vec<String>> = std::mem::take(&mut all[i].covers)
            .iter()
            .map(|subjects| sorted_names(subjects))
            .collect();
        if drop[i] || covers.is_empty() {
            continue;
        }
        for other in overlaps(check) {
            for (j, (c2, s2)) in keys.iter().enumerate() {
                if !drop[j]
                    && c2 == other
                    && covers.contains(s2)
                    && is_beside(&all[i], &all[j])
                    && all[i].severity <= all[j].severity
                {
                    drop[j] = true;
                    add_also(&mut all[i], other);
                }
            }
        }
    }
    all.into_iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(f, _)| f)
        .collect()
}

/// Whether two findings are of one board and stand in one place of the report: a finding that is listed never goes
/// into one that is only counted for its linked board (CFG-14)
fn is_beside(a: &Finding, b: &Finding) -> bool {
    a.board == b.board && a.linked_own == b.linked_own
}

fn add_also(f: &mut Finding, check: &str) {
    if !f.also.iter().any(|a| a == check) {
        f.also.push(check.to_string());
    }
}

/// Worst first, then catalogue order (category, number), then the fingerprint (DIAG-4)
fn sort(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| order_key(&a.check).cmp(&order_key(&b.check)))
            .then_with(|| a.board.cmp(&b.board))
            .then_with(|| a.fingerprint.cmp(&b.fingerprint))
    });
}
