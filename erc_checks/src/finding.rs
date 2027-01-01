//! [`Finding`]: one type for what every check reports, and [`NotRun`] for a check that could not run.

use crate::board_facts::{self, Fact, TonedDown};
use crate::ctx::Ctx;
use crate::meta::{CheckMeta, Severity};
use crate::project_file::waiver::FindingWaiver;
use erc_analysis::power_states::OffWhile;
use erc_model::{Board, Provenance, Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::fmt;

/// How sure a finding is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// Every fact it rests on comes from the design or a stated source
    Certain,
    /// It rests on an assumed fact (a default, a designator prefix) or a reconstructed one (a PDF property bound to
    /// its part by position, nets traced from a drawing): the facts name the assumption
    Estimate,
    /// Not a rule: a list for a human or an LLM to judge, never counted as an error
    Candidate,
}

/// What a finding is about, with its display name
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SubjectRef {
    pub subject: Subject,
    /// `part`, `pin`, `net`, `sheet`, `label`, `pad`, `board`, or `item` for a thing drawn on the sheet that has no
    /// id of its own (`R1 Value`, `wire of SDA`): then `subject` is its sheet
    pub kind: String,
    /// `R1`, `R1.2`, `/I2C/SDA`, `/MCU/`
    pub name: String,
}

impl fmt::Display for SubjectRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.kind, self.name)
    }
}

/// A fact a finding rests on, with its source (`SCL pull-up = 10 kΩ`, from the schematic)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingFact {
    pub name: String,
    pub value: String,
    pub source: Provenance,
}

/// Where to look in the design files
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// The file, relative to the project directory
    pub file: String,
    /// What is there (`symbol R1`, `label SDA`)
    pub what: String,
    /// The line in the file, when the importer knows it (a KiCad symbol)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// Position in millimetres, when known
    pub at: Option<(f64, f64)>,
    /// The related subject this location shows (`part R302`), one of [`Finding::related`]; `None` for the
    /// subjects' own locations and the check's
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related: Option<String>,
}

impl Location {
    /// The same place: file, what, line and position, whoever it is shown for
    fn same_place(&self, other: &Location) -> bool {
        self.file == other.file
            && self.what == other.what
            && self.line == other.line
            && self.at == other.at
    }
}

/// One thing a check found
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// The catalogue id (`I2C-1`)
    pub check: String,
    /// The catalogue's severity, or the project's override
    pub severity: Severity,
    pub confidence: Confidence,
    /// Board name (a design can have several)
    pub board: String,
    pub subjects: Vec<SubjectRef>,
    /// What the message names besides the subjects (the pull-downs beside the pull-ups it is about): an editor
    /// points at these too, but they stay out of the fingerprint, so adding one keeps waivers and short ids
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<SubjectRef>,
    /// The variant it was found in, when the run was for one
    pub variant: Option<String>,
    /// The listed states it holds in, by name (NET-29); empty when it holds with everything on too
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    pub message: String,
    pub facts: Vec<FindingFact>,
    /// Check id and the sorted subject names, with `@` and a key hash where a drawn item's UUID or an axis tells it
    /// from another (`DRAW-36:item label A|item label B|sheet /@1f0c9a2e`): stable across re-annotation-free edits, what waivers and baselines
    /// key on
    pub fingerprint: String,
    /// The check page (`docs/checks/i2c/i2c-1.md`); the text is [`crate::explain`]
    pub explain: String,
    /// How to fix it
    pub fix: Option<String>,
    pub locations: Vec<Location>,
    /// Overlapping checks whose findings on the same subjects this one supersedes (`also RAIL-1`)
    pub also: Vec<String>,
    /// The subject sets of narrower findings that this one says too, from [`FindingBuilder::covers`]. The engine
    /// folds those in and empties the list, so a report never has it
    #[serde(skip)]
    pub covers: Vec<Vec<SubjectRef>>,
    /// The checks whose finding on the same net settles this one when it is corrected, as
    /// [`FindingBuilder::settled_by`] said; only what folds the findings under their causes reads it
    #[serde(skip)]
    pub settled_by: Vec<&'static str>,
    /// New or unchanged against the baseline, when the run was compared with one ([`crate::Report::compare`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<BaselineState>,
    /// The hash of the inputs the verdict rests on ([`input_hash`]), for checks that judge part data against
    /// requirements: a waiver pinned to it goes stale when any input changes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
    /// The project file's waiver that matched it, and whether it applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver: Option<FindingWaiver>,
    /// A few characters that name it in this run (`k3f`, written `#k3f`), from the hash of its board,
    /// fingerprint ([`crate::short_id`]); empty until the run assigns it
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short_id: String,
    /// The severity its own check gave it, where a consequence folded under it is more severe and raised
    /// [`Finding::severity`] ([`crate::cause`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_severity: Option<Severity>,
    /// The facts about the board that make it less severe than its check rates it (CFG-15)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toned_down: Option<TonedDown>,
    /// The finding that names the cause of this one, and that a report shows in its place ([`crate::cause`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folded_into: Option<FindingRef>,
    /// A linked board has it by itself, whatever it is linked to (CFG-14): a report counts it for that board and does
    /// not list it, and it does not fail the run
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub linked_own: bool,
    /// What it is known by besides the fingerprint
    #[serde(skip)]
    pub identity: crate::link::Identity,
}

/// Another finding of the same run and board
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingRef {
    pub check: String,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub short_id: String,
}

impl FindingRef {
    pub fn to(f: &Finding) -> FindingRef {
        FindingRef {
            check: f.check.clone(),
            fingerprint: f.fingerprint.clone(),
            short_id: f.short_id.clone(),
        }
    }
}

/// A finding against a baseline report, matched by board and fingerprint
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaselineState {
    /// Not in the baseline
    New,
    /// In the baseline too
    Unchanged,
}

/// The version prefix of [`input_hash`]
pub const INPUT_HASH_VERSION: &str = "in1";

/// 8 hex digits of the SHA-256 of `keys` joined by newlines: a fingerprint's tail for [`FindingBuilder::key`]
fn key_hash(keys: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(keys.join("\n").as_bytes());
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// The hash of what a verdict rests on: `in1:` and 16 hex digits, the first 8 bytes of the SHA-256 of the
/// `name=value` lines sorted by name and joined by `\n`. The same inputs in any order give the same hash; any
/// changed name or value gives another.
pub fn input_hash<N: AsRef<str>, V: AsRef<str>>(inputs: &[(N, V)]) -> String {
    use sha2::{Digest, Sha256};
    let mut lines: Vec<String> = inputs
        .iter()
        .map(|(n, v)| format!("{}={}", n.as_ref(), v.as_ref()))
        .collect();
    lines.sort();
    let digest = Sha256::digest(lines.join("\n").as_bytes());
    let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("{INPUT_HASH_VERSION}:{hex}")
}

impl Finding {
    /// The fingerprint without the key hash that [`FindingBuilder::key`] adds (`@` and 8 hex digits): the check and
    /// the subject names
    pub fn fingerprint_names(&self) -> &str {
        match self.fingerprint.rsplit_once('@') {
            Some((names, key)) if key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit()) => {
                names
            }
            _ => &self.fingerprint,
        }
    }

    /// Whether a waiver of the project file applies to it
    pub fn waived(&self) -> bool {
        self.waiver.as_ref().is_some_and(FindingWaiver::applied)
    }

    /// The severity its own check gave it, whatever is folded under it
    pub fn severity(&self) -> Severity {
        self.own_severity.unwrap_or(self.severity)
    }

    /// Whether it is a consequence folded under `cause`
    pub fn is_folded_into(&self, cause: &Finding) -> bool {
        self.folded_into.as_ref().is_some_and(|r| {
            r.fingerprint == cause.fingerprint
                && self.board == cause.board
                && self.variant == cause.variant
        })
    }

    /// Whether it is folded under another finding of its own check, as one more place of the same fault
    pub fn repeats(&self) -> bool {
        self.folded_into
            .as_ref()
            .is_some_and(|r| r.check == self.check)
    }

    /// Makes it the finding its own check reported, not folded and at its own severity
    pub fn unfold(&mut self) {
        self.folded_into = None;
        self.severity = self.own_severity.take().unwrap_or(self.severity);
    }

    /// The subject names as a sorted set, for comparing findings of different checks
    pub fn subject_names(&self) -> Vec<String> {
        sorted_names(&self.subjects)
    }
}

/// The names of subjects, sorted
pub(crate) fn sorted_names(subjects: &[SubjectRef]) -> Vec<String> {
    let mut v: Vec<String> = subjects.iter().map(|s| s.to_string()).collect();
    v.sort();
    v
}

/// A check that did not run: which need was missing and what would provide it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotRun {
    pub check: String,
    pub need: String,
    /// Why it is missing and what would enable the check, then what the check page says the check looks at
    pub hint: String,
}

/// Builds a [`Finding`] for a check on the context's board: `cx.finding(&META).net(n).message(..).build()`
pub struct FindingBuilder<'c, 'a> {
    cx: &'c Ctx<'a>,
    meta: &'static CheckMeta,
    subjects: Vec<Subject>,
    related: Vec<Subject>,
    message: String,
    facts: Vec<FindingFact>,
    fix: Option<String>,
    candidate: bool,
    estimate: bool,
    severity: Option<Severity>,
    items: Vec<SubjectRef>,
    locations: Vec<Location>,
    inputs: Vec<(String, String)>,
    /// What tells this finding from another of the check over the same subject names: drawn items' UUIDs, an
    /// axis. Folded into the fingerprint, never shown
    keys: Vec<String>,
    /// What [`Finding::covers`] names
    covers: Vec<Vec<Subject>>,
    /// What [`Finding::settled_by`] names
    settled_by: Vec<&'static str>,
    states: Vec<String>,
    follows: Vec<Fact>,
}

impl<'c, 'a> FindingBuilder<'c, 'a> {
    pub(crate) fn new(cx: &'c Ctx<'a>, meta: &'static CheckMeta) -> Self {
        FindingBuilder {
            cx,
            meta,
            subjects: Vec::new(),
            related: Vec::new(),
            message: String::new(),
            facts: Vec::new(),
            fix: None,
            candidate: false,
            estimate: false,
            severity: None,
            items: Vec::new(),
            locations: Vec::new(),
            inputs: Vec::new(),
            keys: Vec::new(),
            covers: Vec::new(),
            settled_by: Vec::new(),
            states: Vec::new(),
            follows: Vec::new(),
        }
    }

    pub fn subject(mut self, s: Subject) -> Self {
        if !self.subjects.contains(&s) {
            self.subjects.push(s);
        }
        self
    }

    pub fn part(self, p: erc_model::PartId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Part(b, p))
    }

    pub fn parts(self, parts: impl IntoIterator<Item = erc_model::PartId>) -> Self {
        parts.into_iter().fold(self, |f, p| f.part(p))
    }

    pub fn net(self, n: erc_model::NetId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Net(b, n))
    }

    pub fn nets(self, nets: impl IntoIterator<Item = erc_model::NetId>) -> Self {
        nets.into_iter().fold(self, |f, n| f.net(n))
    }

    pub fn pin(self, p: erc_model::PinId) -> Self {
        let b = self.cx.board_id;
        self.subject(Subject::Pin(b, p))
    }

    pub fn pins(self, pins: impl IntoIterator<Item = erc_model::PinId>) -> Self {
        pins.into_iter().fold(self, |f, p| f.pin(p))
    }

    /// Something the message names that the finding is not about (a pull-down beside the pull-ups, the GPIO that
    /// drives a rail): [`Finding::related`], out of the fingerprint. A subject already among the subjects is left out
    pub fn related(mut self, s: Subject) -> Self {
        if !self.related.contains(&s) {
            self.related.push(s);
        }
        self
    }

    /// [`FindingBuilder::related`] for parts of the context's board
    pub fn related_parts(self, parts: impl IntoIterator<Item = erc_model::PartId>) -> Self {
        let b = self.cx.board_id;
        parts
            .into_iter()
            .fold(self, |f, p| f.related(Subject::Part(b, p)))
    }

    /// [`FindingBuilder::related`] for pins of the context's board
    pub fn related_pins(self, pins: impl IntoIterator<Item = erc_model::PinId>) -> Self {
        let b = self.cx.board_id;
        pins.into_iter()
            .fold(self, |f, p| f.related(Subject::Pin(b, p)))
    }

    /// [`FindingBuilder::related`] for nets of the context's board
    pub fn related_nets(self, nets: impl IntoIterator<Item = erc_model::NetId>) -> Self {
        let b = self.cx.board_id;
        nets.into_iter()
            .fold(self, |f, n| f.related(Subject::Net(b, n)))
    }

    /// A thing drawn on `sheet` that has no id: a subject by name, in the fingerprint like any other. The caller
    /// says where it is with [`FindingBuilder::location`]
    pub fn item(mut self, sheet: Subject, name: impl Into<String>) -> Self {
        let item = SubjectRef {
            subject: sheet,
            kind: "item".to_string(),
            name: name.into(),
        };
        if !self.items.contains(&item) {
            self.items.push(item);
        }
        self
    }

    /// A part of the context's board, which is one of several linked: a subject under the name the joined boards give
    /// it (`sensor/J1`)
    pub(crate) fn linked_part(mut self, part: erc_model::PartId) -> Self {
        let id = self.cx.board_id;
        self.items.push(part_ref(self.cx.design, (id, part)));
        let at = locations(self.cx.board(), Subject::Part(id, part));
        self.locations.extend(at);
        self
    }

    /// A drawn item of a sheet's scene: [`FindingBuilder::item`] by its name, told apart from another of the same
    /// name (two labels `SDA` on one sheet) by its file UUID
    pub fn scene_item(self, sheet: Subject, item: &erc_analysis::scene::Item) -> Self {
        self.item(sheet, item.name.clone()).key(item.uuid.clone())
    }

    /// Something that tells this finding from another of the check over the same subject names (two labels of one
    /// name, a column and a row): folded into the fingerprint as a short hash, never shown
    pub fn key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if !key.is_empty() && !self.keys.contains(&key) {
            self.keys.push(key);
        }
        self
    }

    /// The subjects of a finding of an overlapping check that this one says too, one call for each: a finding on a
    /// group of lines covers the other check's finding on each line. Only a check in this one's `overlaps` is folded
    /// in, on exactly these subjects, and never a more severe finding. Out of the fingerprint.
    pub fn covers(mut self, subjects: impl IntoIterator<Item = Subject>) -> Self {
        self.covers.push(subjects.into_iter().collect());
        self
    }

    /// Correcting a finding of `check` on the same net settles this one too. For the pairs of checks where this is so
    /// of some findings only ([`crate::cause::Consequence::when_said`]).
    pub fn settled_by(mut self, check: &'static str) -> Self {
        self.settled_by.push(check);
        self
    }

    /// The listed states it holds in ([`Finding::states`]), as the power analysis says why a rail is off
    pub fn while_off(mut self, why: &OffWhile) -> Self {
        for state in &why.states {
            if !self.states.contains(state) {
                self.states.push(state.clone());
            }
        }
        self
    }

    /// The listed states that a finding on several lines holds in: those of any of them, none when one of the lines
    /// holds with everything on
    pub fn while_any_off<'w>(self, whys: impl IntoIterator<Item = &'w OffWhile>) -> Self {
        let whys: Vec<&OffWhile> = whys.into_iter().collect();
        if whys.iter().any(|why| why.states.is_empty()) {
            return self;
        }
        whys.into_iter().fold(self, Self::while_off)
    }

    /// Where to look, besides what the subjects say
    pub fn location(mut self, l: Location) -> Self {
        self.locations.push(l);
        self
    }

    pub fn message(mut self, m: impl Into<String>) -> Self {
        self.message = m.into();
        self
    }

    /// A fact the finding rests on; an assumed or reconstructed one ([`Provenance::is_estimate`]) makes the finding
    /// an estimate. The same fact twice is one.
    pub fn fact(
        mut self,
        name: impl Into<String>,
        value: impl fmt::Display,
        source: Provenance,
    ) -> Self {
        if source.is_estimate() {
            self.estimate = true;
        }
        let fact = FindingFact {
            name: name.into(),
            value: value.to_string(),
            source,
        };
        if !self.facts.contains(&fact) {
            self.facts.push(fact);
        }
        self
    }

    /// An input of the verdict for [`Finding::input_hash`] (`C4.Vworking = 3.3`, `Mpn1.rated_voltage = 6.3`,
    /// `derating.ceramic_capacitor_v = 1.5`): name every value the verdict rests on, so a change to any of them
    /// makes a waiver of the finding stale
    pub fn input(mut self, name: impl Into<String>, value: impl fmt::Display) -> Self {
        self.inputs.push((name.into(), value.to_string()));
        self
    }

    pub fn fix(mut self, f: impl Into<String>) -> Self {
        self.fix = Some(f.into());
        self
    }

    /// A severity other than the catalogue's for this finding, where the check page says so (`PIN-3`: a
    /// polyfuse-only output one level lower); the project's override still wins
    pub fn severity(mut self, s: Severity) -> Self {
        self.severity = Some(s);
        self
    }

    /// Whether it is one of the findings that the check's rule for `fact` means (CFG-15), where the rule means only
    /// some of them: with `is_meant` and the fact stated for the board, it is toned down
    pub(crate) fn follows(mut self, fact: Fact, is_meant: bool) -> Self {
        if is_meant {
            self.follows.push(fact);
        }
        self
    }

    /// A candidate for a human or an LLM to judge, not a rule's verdict
    pub fn candidate(mut self) -> Self {
        self.candidate = true;
        self
    }

    /// A fact for every pin of the finding whose function the project file states, as the check read it
    fn stated_functions(mut self) -> Self {
        let board = self.cx.board();
        let pins: Vec<Subject> = self.subjects.iter().chain(&self.related).copied().collect();
        for subject in pins {
            if let Subject::Pin(_, pin) = subject
                && let Some(function) = &board.pin(pin).function
            {
                let name = format!("{} function", board.pin_name(pin));
                self = self.fact(name, function.value.words(), function.source.clone());
            }
        }
        self
    }

    pub fn build(self) -> Finding {
        self.stated_functions().finish()
    }

    fn finish(self) -> Finding {
        let board = self.cx.board();
        let mut subjects: Vec<SubjectRef> = self
            .subjects
            .iter()
            .map(|s| subject_ref(board, *s))
            .chain(self.items)
            .collect();
        sort_refs(&mut subjects);
        let mut names: Vec<String> = subjects.iter().map(|s| s.to_string()).collect();
        names.sort();
        let mut fingerprint = format!("{}:{}", self.meta.id, names.join("|"));
        if !self.keys.is_empty() {
            let mut keys = self.keys;
            keys.sort();
            fingerprint.push('@');
            fingerprint.push_str(&key_hash(&keys));
        }
        let related: Vec<Subject> = self
            .related
            .into_iter()
            .filter(|s| !self.subjects.contains(s))
            .collect();
        let mut related_refs: Vec<SubjectRef> =
            related.iter().map(|s| subject_ref(board, *s)).collect();
        sort_refs(&mut related_refs);
        let mut locations: Vec<Location> = self
            .subjects
            .iter()
            .flat_map(|s| locations(board, *s))
            .chain(self.locations)
            .collect();
        // A related subject's locations the subjects do not already show (a related pin of a subject part)
        for s in &related {
            let name = subject_ref(board, *s).to_string();
            for mut l in self::locations(board, *s) {
                if !locations.iter().any(|o| o.same_place(&l)) {
                    l.related = Some(name.clone());
                    locations.push(l);
                }
            }
        }
        sort_locations(&mut locations);
        let config = self.cx.config();
        let mut facts = self.facts;
        for fact in &mut facts {
            if let Provenance::ProjectFile { file, key } = &fact.source
                && config.file.as_ref() == Some(file)
            {
                fact.source = config.source(key);
            }
        }
        let severity = self.cx.severity_or(self.meta, self.severity);
        let (severity, toned_down) =
            board_facts::rate(self.cx, self.meta, severity, &subjects, &self.follows);
        Finding {
            check: self.meta.id.to_string(),
            severity,
            confidence: if self.candidate {
                Confidence::Candidate
            } else if self.estimate
                || board
                    .source
                    .connectivity
                    .as_ref()
                    .is_some_and(Provenance::is_estimate)
            {
                // A board whose nets were traced from a drawing: every finding on it is as sure as the tracing
                Confidence::Estimate
            } else {
                Confidence::Certain
            },
            board: board.name.clone(),
            subjects,
            related: related_refs,
            variant: self
                .cx
                .variant
                .map(|v| board.variants[v.index()].name.clone()),
            states: self.states,
            message: self.message,
            facts,
            fingerprint,
            explain: self.meta.doc_link(),
            fix: self.fix,
            locations,
            also: Vec::new(),
            covers: self
                .covers
                .iter()
                .map(|set| set.iter().map(|s| subject_ref(board, *s)).collect())
                .collect(),
            settled_by: self.settled_by,
            baseline: None,
            input_hash: (!self.inputs.is_empty()).then(|| input_hash(&self.inputs)),
            waiver: None,
            short_id: String::new(),
            own_severity: None,
            toned_down,
            folded_into: None,
            linked_own: false,
            identity: crate::link::Identity::default(),
        }
    }
}

/// Locations by file, then by what is there, in natural order, without repeats
pub(crate) fn sort_locations(locations: &mut Vec<Location>) {
    locations
        .sort_by(|a, b| natural_cmp(&a.file, &b.file).then_with(|| natural_cmp(&a.what, &b.what)));
    locations.dedup();
}

/// Subjects by kind (board, sheet, net, part, pin, ...), then by name in natural order
fn sort_refs(refs: &mut [SubjectRef]) {
    refs.sort_by(|a, b| {
        kind_order(&a.kind)
            .cmp(&kind_order(&b.kind))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
}

fn kind_order(kind: &str) -> usize {
    ["board", "sheet", "net", "part", "pin", "label", "pad"]
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(usize::MAX)
}

/// The display name of a subject
pub fn subject_ref(board: &Board, s: Subject) -> SubjectRef {
    let (kind, name) = match s {
        Subject::Board(_) => ("board", board.name.clone()),
        Subject::Part(_, p) => ("part", board.part(p).designator.clone()),
        Subject::Pin(_, p) => ("pin", board.pin_name(p)),
        Subject::Net(_, n) => ("net", board.net(n).name.clone()),
        Subject::Sheet(_, s) => ("sheet", board.sheet_path(s)),
        Subject::Label(_, l) => ("label", board.label(l).text.clone()),
        Subject::Pad(_, p) => (
            "pad",
            board.layout.as_ref().map_or_else(
                || format!("#{}", p.0),
                |lay| {
                    let pad = lay.pad(p);
                    format!(
                        "{}.{}",
                        lay.footprints[pad.footprint.index()].reference,
                        pad.number
                    )
                },
            ),
        ),
    };
    SubjectRef {
        subject: s,
        kind: kind.to_string(),
        name,
    }
}

/// A part of any board of a linked design, named as the joined boards name it (`J1`, `sensor/J1`)
pub(crate) fn part_ref(
    design: &erc_model::Design,
    part: (erc_model::BoardId, erc_model::PartId),
) -> SubjectRef {
    SubjectRef {
        subject: Subject::Part(part.0, part.1),
        kind: "part".to_owned(),
        name: crate::link::name_of(design, part),
    }
}

fn mm(p: erc_model::Pt) -> (f64, f64) {
    (p.x as f64 / 1e6, p.y as f64 / 1e6)
}

/// Where a subject is drawn: a part's placed units, a pin's part, a net's labels
pub(crate) fn locations(board: &Board, s: Subject) -> Vec<Location> {
    // A board read from a PDF: its sheets are pages of that file, the sheet files it names are not there
    let pdf = match &board.source.connectivity {
        Some(Provenance::Pdf { file, .. }) => Some(file.as_str()),
        _ => None,
    };
    let sheet_file = |s: erc_model::SheetId| match pdf {
        Some(f) => f.to_string(),
        None => board.sheet(s).file.clone(),
    };
    // ` on page 3 (MCU.SchDoc)` for a PDF, nothing otherwise
    let on_page = |s: erc_model::SheetId| {
        let sheet = board.sheet(s);
        match (pdf, &sheet.page) {
            (Some(_), Some(page)) if sheet.file.is_empty() => format!(" on page {page}"),
            (Some(_), Some(page)) => format!(" on page {page} ({})", sheet.file),
            _ => String::new(),
        }
    };
    let part_locations = |p: erc_model::PartId| {
        let part = board.part(p);
        part.units
            .iter()
            .map(|u| Location {
                file: sheet_file(u.sheet),
                what: format!("symbol {}{}", part.designator, on_page(u.sheet)),
                line: u.line,
                at: u.at.map(|a| mm(a.at)),
                related: None,
            })
            .collect::<Vec<_>>()
    };
    match s {
        Subject::Part(_, p) => part_locations(p),
        Subject::Pin(_, p) => part_locations(board.pin(p).part),
        Subject::Net(_, n) => board
            .net(n)
            .labels
            .iter()
            .map(|l| board.label(*l))
            .filter(|l| !l.kind.is_power())
            .take(5)
            .map(|l| Location {
                file: sheet_file(l.sheet),
                what: format!("{} label {}{}", l.kind.name(), l.text, on_page(l.sheet)),
                line: None,
                at: l.at.map(mm),
                related: None,
            })
            .collect(),
        Subject::Sheet(_, s) => vec![Location {
            file: sheet_file(s),
            what: format!("sheet {}{}", board.sheet_path(s), on_page(s)),
            line: None,
            at: None,
            related: None,
        }],
        Subject::Label(_, l) => {
            let l = board.label(l);
            vec![Location {
                file: sheet_file(l.sheet),
                what: format!("{} label {}{}", l.kind.name(), l.text, on_page(l.sheet)),
                line: None,
                at: l.at.map(mm),
                related: None,
            }]
        }
        Subject::Board(_) | Subject::Pad(..) => Vec::new(),
    }
}
