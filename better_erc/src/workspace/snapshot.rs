//! [`Snapshot`]: one load of a project, whole and unchanging.

use super::inputs::{Hash, Inputs};
use super::item::{Item, ItemRef};
use super::names::Names;
use super::product::Product;
use super::query::{Drawings, Named};
use super::states::{NamedState, ProjectState, StateError, Switch, SwitchKey, SwitchSet};
use super::{OpenSpec, ProjectName, source, switches};
use crate::review::{self, Review, ReviewEdit, ReviewError, Reviews, Standing};
use erc_analysis::Interfaces;
use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::feed::Feeds;
use erc_analysis::i2c::I2cBuses;
use erc_analysis::i2c_address::{AddressInputs, I2cDevice};
use erc_analysis::passive_role::PassiveRoles;
use erc_analysis::passive_tech::PassiveTech;
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::power_states::{PowerState, PowerStates};
use erc_analysis::power_tree::PowerTree;
use erc_analysis::value::Values;
use erc_calc::ProjectFacts;
use erc_checks::electrical::Electrical;
use erc_checks::engine::{self, Analysed};
use erc_checks::mated::Carried;
use erc_checks::project_file::edit::{Edit, EditError, Seen};
use erc_checks::project_file::{self, ProjectFile};
use erc_checks::states::{LinkedBoards, Switchboard};
use erc_checks::{CheckError, CheckRun, Config, Ctx, OpenOptions, Project, RunOptions};
use erc_model::part_data::McuPins;
use erc_model::system::SystemMap;
use erc_model::{Board, BoardId, Design, NetId, PartId, PinId, Subject, Time, VariantId, View};
use erc_parts::PartsLock;
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A project as one load read it: its boards, those linked to them, the check run and the analyses.
///
/// A reload gives another snapshot and leaves this one as it is, so a reader that holds one never sees half a change.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub project: ProjectName,
    /// Higher in a later snapshot, whatever the project
    pub generation: u64,
    /// The directory the design's files are relative to
    pub dir: PathBuf,
    /// The main file in `dir`
    pub main: String,
    /// The importer's name (`kicad`, `altium`)
    pub importer: &'static str,
    /// What it was opened and checked with, for another revision of it treated alike: KiCad's font and the caller's
    /// settings. Without the source of imports, which keeps files that are on disk.
    pub opened: OpenOptions,
    /// The project's own boards, then those linked to them, with the links
    pub design: Arc<Design>,
    /// How many of the boards are the project's own
    pub own_boards: usize,
    /// The file each board is read from, for [`Snapshot::board_source`]
    sources: Arc<Vec<Option<PathBuf>>>,
    /// The check run, or why the checks could not run
    pub run: Result<Arc<CheckRun>, Arc<CheckError>>,
    /// What is analysed as one circuit: the linked boards together, else each board. Every linked board is attached.
    pub circuits: Arc<Vec<Circuit>>,
    /// The same circuits in any state of the product
    pub(crate) product: Arc<Product>,
    switches: Arc<Vec<Switch>>,
    named_states: Arc<Vec<NamedState>>,
    /// What the pins of linked connectors carry on their own board; a pin that is not in it: not known
    pub(super) carried: BTreeMap<(BoardId, PinId), Carried>,
    pub(super) names: Names,
    /// What the project file says; `None` without one
    pub project_file: Option<Arc<ProjectFile>>,
    /// The verdicts on its nets and parts, or why the review file cannot be used
    pub reviews: Result<Arc<Reviews>, Arc<ReviewError>>,
    /// The files it was read from
    pub(super) inputs: Inputs,
    pub(super) drawings: Drawings,
}

/// What the boards of a circuit are together
#[derive(Clone, Debug)]
pub struct Circuit {
    /// The system as one board when boards are linked, else the snapshot's design
    pub design: Arc<Design>,
    /// The circuit's board in `design`
    pub board: BoardId,
    /// The way back to the linked boards; `None` for a board by itself
    pub map: Option<Arc<SystemMap>>,
    pub variant: Option<VariantId>,
    pub analyses: Arc<Analyses>,
    /// Of each net, the boards' nets it joins, the one that names it first
    members: Vec<Vec<(BoardId, NetId)>>,
    nets: BTreeMap<(BoardId, NetId), NetId>,
    parts: BTreeMap<(BoardId, PartId), PartId>,
    pins: BTreeMap<(BoardId, PinId), PinId>,
}

/// The analyses of a circuit, with the ids of its board
#[derive(Clone, Debug)]
pub struct Analyses {
    pub classes: PartClasses,
    pub values: Values,
    pub power: Power,
    pub feeds: Feeds,
    /// The part files' entries for the board's parts
    pub part_data: BoardParts,
    /// The project's own part files
    pub part_files: ProjectParts,
    pub mcu: McuPins,
    pub pins: Pins,
    pub conduction: Conduction,
    pub passive_roles: PassiveRoles,
    pub passive_tech: PassiveTech,
    /// The parts snapshot of the project
    pub lock: Option<PartsLock>,
    /// What the project states for the calculations
    pub facts: ProjectFacts,
    pub power_tree: PowerTree,
    pub power_states: PowerStates,
    pub i2c: I2cBuses,
    /// The interfaces besides I2C
    pub interfaces: Interfaces,
    /// The parts whose I2C addresses the part data gives
    pub i2c_devices: Vec<I2cDevice>,
    /// The levels at the inputs and the voltages across the parts, as the checks work them out
    pub electrical: Electrical,
}

impl Snapshot {
    /// Checks and analyses an opened project; the generation is set when it is published
    pub(crate) fn of(name: &ProjectName, project: Project, spec: &OpenSpec) -> Snapshot {
        let (run, kept) = match project.check_with(&spec.check, Kept::of) {
            Ok((run, kept)) => (Ok(run), kept),
            // Boards and circuits show without a run too
            Err(error) => (Err(error), without_run(&project, &spec.check.run)),
        };
        let own_boards = project.imported.design.boards.len();
        let mut opened = OpenOptions {
            boards: None,
            ..spec.open.clone()
        };
        opened.config.overlay(&spec.check.run.config);
        let reviews = Reviews::load(&project.dir.join(review::file_name(&project.main)), name);
        let linked = &kept.opts.config.linked;
        let from = (project.dir.as_path(), project.main.as_str());
        let sources = source::of_boards(from, own_boards, &kept.design, linked);
        let product = Product::new(kept.design.clone(), kept.opts, kept.circuits.clone());
        let mut snapshot = Snapshot {
            project: name.clone(),
            generation: 0,
            names: Names::new(&kept.design),
            own_boards,
            sources: Arc::new(sources),
            circuits: kept.circuits,
            named_states: Arc::new(product.named()),
            switches: Arc::default(),
            product: Arc::new(product),
            carried: kept.carried,
            design: kept.design,
            run: run.map(Arc::new).map_err(Arc::new),
            dir: project.dir,
            main: project.main,
            importer: project.importer,
            opened,
            project_file: project.file.map(Arc::new),
            reviews: reviews.map(Arc::new).map_err(Arc::new),
            inputs: Inputs::default(),
            drawings: Drawings::default(),
        };
        // The analyses without the boards a named state takes off are ready before somebody chooses it
        for state in snapshot.named_states.iter() {
            product_without(&snapshot.product, &state.changed);
        }
        snapshot.switches = Arc::new(switches::list(&snapshot));
        snapshot
    }

    /// Every switch of the product: the linked boards, the sources, the supplies, each kind in natural order
    pub fn switches(&self) -> &[Switch] {
        &self.switches
    }

    /// The states the project file names, by name
    pub fn named_states(&self) -> &[NamedState] {
        &self.named_states
    }

    /// The state by its name: Off, All on, or one the project file names
    pub(crate) fn choose(&self, name: &str) -> Result<ProjectState, StateError> {
        self.product.choose(name, &self.named_states)
    }

    /// The state with these switches changed
    pub(super) fn state_of(&self, changed: &SwitchSet) -> Result<ProjectState, StateError> {
        let keys: Vec<SwitchKey> = changed.iter().filter(|k| !self.has(k)).cloned().collect();
        if keys.is_empty() {
            return Ok(self.product.state_of(changed.clone(), &self.named_states));
        }
        Err(StateError::NoSwitch {
            keys,
            known: self.switches.iter().map(|s| s.key.clone()).collect(),
        })
    }

    /// What `state`, of an earlier snapshot, is in this one, and the switches this one no longer has
    pub(super) fn carry_over(&self, state: &ProjectState) -> (ProjectState, Vec<SwitchKey>) {
        let (kept, lost): (SwitchSet, SwitchSet) =
            state.changed.iter().cloned().partition(|key| self.has(key));
        let by_name = state.name.as_deref().map(|name| self.choose(name));
        let state = match by_name {
            Some(Ok(state)) => state,
            Some(Err(_)) | None => self.product.state_of(kept, &self.named_states),
        };
        (state, lost.into_iter().collect())
    }

    fn has(&self, key: &SwitchKey) -> bool {
        self.switches.iter().any(|s| s.key == *key)
    }

    /// Does `edits` to the project file, all of them or none, and gives its path; a design without one gets it. It
    /// reads and writes the disk: not for the thread of a UI. The snapshot stays as it is: hand the path to
    /// [`Workspace::files_changed`](super::Workspace::files_changed) for the next one.
    ///
    /// # Errors
    ///
    /// The file changed since this snapshot was read, or an edit cannot be done; the file is as it was.
    pub fn edit(&self, edits: &[Edit]) -> Result<PathBuf, EditError> {
        let seen = match &self.project_file {
            Some(file) => &file.seen,
            None => &Seen::Absent,
        };
        project_file::write(&self.dir, &self.main, seen, edits)
    }

    /// The review file, whether it is there or not
    pub fn review_path(&self) -> PathBuf {
        self.dir.join(review::file_name(&self.main))
    }

    /// Whether `item` has a verdict that holds. A net or part whose connections are others than those judged has lost
    /// its verdict.
    pub fn standing(&self, item: &ItemRef) -> Standing {
        let reviews = match &self.reviews {
            Ok(reviews) => reviews,
            Err(e) => return Standing::Unknown(e.to_string()),
        };
        match reviews.get(item) {
            None => Standing::Open,
            Some(r) if self.connections(item).as_ref() == Some(&r.connections) => {
                Standing::Given(r.clone())
            }
            Some(r) => Standing::Changed(r.clone()),
        }
    }

    /// The hash of the connections of a net or part of the project's own boards
    fn connections(&self, item: &ItemRef) -> Option<String> {
        let subject = self.resolve(item)?;
        let is_own = self.is_own(subject.board());
        is_own.then(|| review::connections(&self.design, subject))?
    }

    /// Does `edits` to the review file, all of them or none, and gives its path. A verdict given on `today` rests on
    /// the connections in this snapshot. Like [`Snapshot::edit`] it reads and writes the disk and leaves the snapshot
    /// as it is. Verdicts on other items written meanwhile stay.
    ///
    /// # Errors
    ///
    /// The review file cannot be used or written, or an item is no net or part of the project's own boards; the file
    /// is as it was.
    pub fn review(&self, edits: &[ReviewEdit], today: Time) -> Result<PathBuf, ReviewError> {
        let mut changes = Vec::with_capacity(edits.len());
        for edit in edits {
            changes.push(match edit {
                ReviewEdit::TakeBack(item) => (item.clone(), None),
                ReviewEdit::Give {
                    item,
                    verdict,
                    comment,
                    audience,
                } => {
                    let connections = self
                        .connections(item)
                        .ok_or_else(|| ReviewError::NoSuchItem(Box::new(item.clone())))?;
                    let review = Review {
                        item: item.clone(),
                        verdict: *verdict,
                        comment: comment.clone(),
                        audience: audience.clone(),
                        date: today,
                        connections,
                    };
                    (item.clone(), Some(review))
                }
            });
        }
        let path = self.review_path();
        review::write(&path, &self.project, &changes)?;
        Ok(path)
    }

    /// This load with the review file as it is now, for a change of nothing else
    pub(super) fn with_reviews_of_now(&self) -> Snapshot {
        let reviews = Reviews::load(&self.review_path(), &self.project);
        Snapshot {
            reviews: reviews.map(Arc::new).map_err(Arc::new),
            ..self.clone()
        }
    }

    /// The hash of `file` as the design was read from it; `None` for a file it was not read from. It resolves the
    /// path on the disk.
    pub fn file_hash(&self, file: &Path) -> Option<Hash> {
        self.inputs.hash_of(file)
    }

    /// Whether the board is the project's own, not one linked to it
    pub fn is_own(&self, board: BoardId) -> bool {
        board.index() < self.own_boards
    }

    /// The file each board of the design is read from, as [`Workspace::open`](super::Workspace::open) takes it; `None`
    /// for one that no file of its own describes.
    ///
    /// The path is absolute, with links and `..` resolved, as [`design_file`](super::design_file) gives it: the board of
    /// a linked project and the same project opened by itself give the same path, and so do two instances of one board
    /// (`dut@A`, `dut@B`).
    pub fn board_source(&self, board: BoardId) -> Option<&Path> {
        self.sources.get(board.index())?.as_deref()
    }

    /// Whether other boards are linked to the project's
    pub fn is_system(&self) -> bool {
        !self.design.links.is_empty()
    }

    /// The names of an item of [`Snapshot::design`]; `None` when the design has no such item
    pub fn item(&self, subject: Subject) -> Option<ItemRef> {
        let (board, item) = self.names.item(&self.design, subject)?;
        Some(ItemRef {
            project: self.project.clone(),
            board,
            item,
        })
    }

    /// The item of [`Snapshot::design`] that `item` names; `None` when it is of another project or gone, and for a
    /// drawn thing, which [`Snapshot::sheet_of_drawn`] and [`Selection::drawn`](super::Selection::drawn) find
    pub fn resolve(&self, item: &ItemRef) -> Option<Subject> {
        if item.project != self.project {
            return None;
        }
        self.names.subject(&self.design, &item.board, &item.item)
    }

    /// The sheet that a drawn thing is on, also when it is not on it any more; `None` for another item
    pub fn sheet_of_drawn(&self, item: &ItemRef) -> Option<Subject> {
        let Item::Drawn { sheet, .. } = &item.item else {
            return None;
        };
        self.resolve(&ItemRef {
            item: Item::Sheet(sheet.clone()),
            ..item.clone()
        })
    }

    /// The board that `item` is on
    pub fn board_of(&self, item: &ItemRef) -> Option<BoardId> {
        self.resolve(&ItemRef {
            item: Item::Board,
            ..item.clone()
        })
        .map(Subject::board)
    }

    /// The circuit a board is in
    pub fn circuit(&self, board: BoardId) -> Option<&Circuit> {
        self.circuits.iter().find(|c| c.has(board))
    }

    /// The item behind an item of one of its circuits
    pub(super) fn item_of(&self, circuit: &Circuit, subject: Subject) -> ItemRef {
        self.item(circuit.origin(subject))
            .expect("a circuit's items are those of the snapshot's design")
    }

    pub(super) fn named_part(&self, circuit: &Circuit, part: PartId) -> Named {
        Named {
            item: self.item_of(circuit, Subject::Part(circuit.board, part)),
            name: circuit.on().part(part).designator.clone(),
        }
    }

    pub(super) fn named_pin(&self, circuit: &Circuit, pin: PinId) -> Named {
        let p = circuit.on().pin(pin);
        Named {
            item: self.item_of(circuit, Subject::Pin(circuit.board, pin)),
            name: format!("{}.{}", circuit.on().part(p.part).designator, p.number),
        }
    }

    pub(super) fn named_net(&self, circuit: &Circuit, net: NetId) -> Named {
        Named {
            item: self.item_of(circuit, Subject::Net(circuit.board, net)),
            name: circuit.on().net(net).name.clone(),
        }
    }
}

/// Works out the circuits without the boards that `changed` takes off
fn product_without(product: &Product, changed: &SwitchSet) {
    product.without(&product.gone(changed));
}

impl Circuit {
    fn new(design: Arc<Design>, board: BoardId, map: Option<Arc<SystemMap>>, cx: &Ctx) -> Circuit {
        let b = design.board(board);
        let back = |s: Subject| map.as_ref().map_or(s, |m| m.subject(s));
        let mut out = Circuit {
            variant: cx.variant,
            analyses: Arc::new(Analyses::of(cx)),
            members: Vec::with_capacity(b.nets.len()),
            nets: BTreeMap::new(),
            parts: BTreeMap::new(),
            pins: BTreeMap::new(),
            map: map.clone(),
            board,
            design: design.clone(),
        };
        for i in 0..b.parts.len() {
            let id = PartId::from_index(i);
            if let Subject::Part(on, part) = back(Subject::Part(board, id)) {
                out.parts.insert((on, part), id);
            }
        }
        for (i, net) in b.nets.iter().enumerate() {
            let id = NetId::from_index(i);
            for pin in &net.pins {
                if let Subject::Pin(on, was) = back(Subject::Pin(board, *pin)) {
                    out.pins.insert((on, was), *pin);
                }
            }
            let members = map
                .as_ref()
                .map_or_else(|| vec![(board, id)], |m| m.members(id).to_vec());
            out.nets.extend(members.iter().map(|m| (*m, id)));
            out.members.push(members);
        }
        out
    }

    /// The board the analyses are of
    pub fn on(&self) -> &Board {
        self.design.board(self.board)
    }

    /// The board as the checked variant mounts it
    pub fn view(&self) -> View<'_> {
        self.on().view(self.variant)
    }

    /// Whether a board of the snapshot is in this circuit
    pub fn has(&self, board: BoardId) -> bool {
        if self.map.is_none() {
            return board == self.board;
        }
        // One that is taken off has nothing left in it
        let part = self.parts.range((board, PartId::from_index(0))..).next();
        part.is_some_and(|((on, _), _)| *on == board)
    }

    /// The board and item of the snapshot's design behind an item of this circuit
    pub fn origin(&self, subject: Subject) -> Subject {
        self.map.as_ref().map_or(subject, |m| m.subject(subject))
    }

    /// The nets of the boards that a net of the circuit joins, the one that names it first
    pub fn members(&self, net: NetId) -> &[(BoardId, NetId)] {
        self.members.get(net.index()).map_or(&[], Vec::as_slice)
    }

    /// The circuit's net that a board's net is part of
    pub fn net(&self, board: BoardId, net: NetId) -> Option<NetId> {
        self.nets.get(&(board, net)).copied()
    }

    /// The circuit's part for a board's part
    pub fn part(&self, board: BoardId, part: PartId) -> Option<PartId> {
        self.parts.get(&(board, part)).copied()
    }

    /// The circuit's pin for a board's connected pin
    pub fn pin(&self, board: BoardId, pin: PinId) -> Option<PinId> {
        self.pins.get(&(board, pin)).copied()
    }

    /// The states the checks look at: All on, Off, and those the project file names
    pub fn states(&self) -> &[PowerState] {
        &self.analyses.power_states.states
    }

    /// The state with every switch in its usual position
    pub fn resting(&self) -> Option<&PowerState> {
        self.analyses.power_states.resting()
    }

    /// The listed state called `name`
    pub(super) fn listed(&self, name: &str) -> Option<&PowerState> {
        self.states().iter().find(|s| s.name == name)
    }

    /// The switches of the circuit; `linked` has the boards it was analysed without
    pub(super) fn switchboard<'a>(&'a self, linked: &'a LinkedBoards<'a>) -> Switchboard<'a> {
        let of = &*self.analyses;
        let graph = erc_analysis::power_states::Graph {
            board: self.on(),
            power: &of.power,
            conduction: &of.conduction,
        };
        Switchboard::new(&of.power_states, &of.power_tree, graph, linked)
    }

    /// What a calculation reads, in a state of the circuit; `None`: every switch in its usual position
    pub fn calc<'a>(&'a self, state: Option<&'a PowerState>) -> erc_calc::Circuit<'a> {
        let of = &*self.analyses;
        erc_calc::Circuit {
            view: self.view(),
            classes: &of.classes,
            values: &of.values,
            power: &of.power,
            feeds: &of.feeds,
            data: &of.part_data,
            part_files: &of.part_files,
            mcu: &of.mcu,
            pins: &of.pins,
            tree: &of.power_tree,
            conduction: &of.conduction,
            states: &of.power_states,
            state: state.or_else(|| self.resting()),
            roles: &of.passive_roles,
            tech: &of.passive_tech,
            lock: of.lock.as_ref(),
            project: &of.facts,
        }
    }
}

impl Analyses {
    fn of(cx: &Ctx) -> Analyses {
        let i2c_devices = AddressInputs {
            view: cx.view(),
            classes: cx.classes(),
            values: cx.values(),
            power: cx.power(),
            pins: cx.pins(),
            data: &cx.part_data().entries,
            i2c: cx.i2c(),
        }
        .devices();
        Analyses {
            classes: cx.classes().clone(),
            values: cx.values().clone(),
            power: cx.power().clone(),
            feeds: cx.feeds().clone(),
            part_data: cx.part_data().clone(),
            part_files: cx.config().part_files.clone(),
            mcu: cx.mcu_pins().clone(),
            pins: cx.pins().clone(),
            conduction: cx.conduction().clone(),
            passive_roles: cx.passive_roles().clone(),
            passive_tech: cx.passive_tech().clone(),
            lock: cx.parts().cloned(),
            facts: crate::calc::project_facts(cx),
            power_tree: cx.power_tree().clone(),
            power_states: cx.power_states().clone(),
            i2c: cx.i2c().clone(),
            interfaces: cx.interfaces().clone(),
            i2c_devices,
            electrical: Electrical::of(cx),
        }
    }
}

/// The circuits of an opened project without a run of the checks, for a command that shows only them
pub(crate) fn product_of(project: &Project, variant: Option<&str>, config: &Config) -> Product {
    let opts = RunOptions {
        variant: variant.map(str::to_owned),
        config: config.clone(),
        parts: project.parts.clone(),
        ..RunOptions::default()
    };
    engine::analyse(&project.imported.design, &opts, |analysed| {
        let design = Arc::new(analysed.design.clone());
        let circuits = Arc::new(circuits(analysed, &design));
        Product::new(design, Arc::new(opts.clone()), circuits)
    })
}

/// The analyses of a project whose checks could not run, with the settings that `run` would have had
fn without_run(project: &Project, run: &RunOptions) -> Kept {
    let mut config = project.config(&run.config);
    // Why a file does not read is what the failed run says
    config.read_paths(&project.dir).ok();
    let opts = RunOptions {
        config,
        parts: run.parts.clone().or_else(|| project.parts.clone()),
        ..run.clone()
    };
    engine::analyse(&project.imported.design, &opts, Kept::of)
}

/// What a snapshot keeps of the analyses of its check run
struct Kept {
    design: Arc<Design>,
    opts: Arc<RunOptions>,
    circuits: Arc<Vec<Circuit>>,
    carried: BTreeMap<(BoardId, PinId), Carried>,
}

impl Kept {
    fn of(analysed: &Analysed) -> Self {
        let design = Arc::new(analysed.design.clone());
        Self {
            circuits: Arc::new(circuits(analysed, &design)),
            opts: Arc::new(analysed.opts.clone()),
            carried: carried(analysed),
            design,
        }
    }
}

/// What the pins of the connectors at both ends of each link carry before they are plugged in
fn carried(analysed: &Analysed) -> BTreeMap<(BoardId, PinId), Carried> {
    let ends = analysed.design.links.iter().flat_map(|l| [l.a, l.b]);
    let pins = ends.flat_map(|(board, part)| {
        let cx = &analysed.boards[board.index()];
        let pins = cx.board().part(part).pins.iter();
        pins.filter_map(move |pin| Some(((board, *pin), Carried::of(cx, *pin)?)))
    });
    pins.collect()
}

/// The linked boards as one circuit, or each board as one; `design` is the analysed one
fn circuits(analysed: &Analysed, design: &Arc<Design>) -> Vec<Circuit> {
    if let Some((map, cx)) = &analysed.system {
        return vec![system_circuit(map, cx)];
    }
    let each = analysed.boards.iter();
    each.map(|cx| Circuit::new(design.clone(), cx.board_id, None, cx))
        .collect()
}

/// The linked boards, all or some of them, as one circuit
pub(super) fn system_circuit(map: &SystemMap, cx: &Ctx) -> Circuit {
    let flat = Arc::new(cx.design.clone());
    Circuit::new(flat, cx.board_id, Some(Arc::new(map.clone())), cx)
}
