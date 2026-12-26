//! What a state of the product is made of (NET-29): switches, each out of its usual position or not.
//!
//! A linked board is attached or detached, a source (a connector, a battery) present or absent, a supply on or off.
//! A state is the set of the switches that are not in their usual position ([`SwitchSet`]); the empty set is
//! [`ALL_ON`]. Checks run in the listed states: [`ALL_ON`], [`OFF`], and those the project file names.

pub use erc_analysis::power_states::{ALL_ON, OFF};

use erc_analysis::power_states::{Cause, Graph, PowerState, PowerStates, SwitchedSupply};
use erc_analysis::power_tree::{PowerTree, Span};
use erc_model::system::{self, JOIN, primary_name};
use erc_model::{Board, Design, NetId, PartId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// What a switch changes
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKind {
    /// A linked board, attached or detached
    Board,
    /// A connector or battery that brings power, present or absent
    Source,
    /// A supply that one driver switches with all its rails, on or off
    Supply,
}

impl SwitchKind {
    /// Every kind, in the order switches are listed
    pub const ALL: [SwitchKind; 3] = [SwitchKind::Board, SwitchKind::Source, SwitchKind::Supply];

    /// The word in front of a key (`board:bluepill@A`)
    pub fn name(self) -> &'static str {
        match self {
            SwitchKind::Board => "board",
            SwitchKind::Source => "source",
            SwitchKind::Supply => "supply",
        }
    }

    /// The word for a switch of this kind that is not in its usual position
    pub fn changed(self) -> &'static str {
        match self {
            SwitchKind::Board => "detached",
            SwitchKind::Source => "absent",
            SwitchKind::Supply => "off",
        }
    }
}

/// Names a switch by what an edit of the schematic keeps: a board's name, a source's designator, the net of a rail.
///
/// As text it is the kind and the name: `board:bluepill@A`, `source:J1`, `supply:+3V3_SD`. A supply with several rails
/// goes by the first of them; an item of a linked board has the board in front (`source:bluepill@A/J1`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct SwitchKey {
    /// What it switches
    pub kind: SwitchKind,
    /// The board's name, the source's designator, or the first rail's net
    pub name: String,
}

/// The switches that are not in their usual position
pub type SwitchSet = BTreeSet<SwitchKey>;

impl SwitchKey {
    /// The key of a linked board
    pub fn board(name: impl Into<String>) -> Self {
        Self::new(SwitchKind::Board, name)
    }

    /// The key of a connector or battery that brings power
    pub fn source(designator: impl Into<String>) -> Self {
        Self::new(SwitchKind::Source, designator)
    }

    /// The key of a switched supply, by its first rail
    pub fn supply(rail: impl Into<String>) -> Self {
        Self::new(SwitchKind::Supply, rail)
    }

    fn new(kind: SwitchKind, name: impl Into<String>) -> Self {
        let name = name.into();
        Self { kind, name }
    }

    /// The switch and its changed position in words: `bluepill@A detached`, `J1 absent`, `+3V3_SD off`
    pub fn changed(&self) -> String {
        format!("{} {}", self.name, self.kind.changed())
    }
}

impl fmt::Display for SwitchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.name(), self.name)
    }
}

impl From<SwitchKey> for String {
    fn from(key: SwitchKey) -> Self {
        key.to_string()
    }
}

/// Why a text is no switch key
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchKeyError(pub String);

impl fmt::Display for SwitchKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(text) = self;
        write!(
            f,
            "`{text}` is no switch: write board:NAME, source:DESIGNATOR or supply:RAIL"
        )
    }
}

impl std::error::Error for SwitchKeyError {}

impl FromStr for SwitchKey {
    type Err = SwitchKeyError;

    fn from_str(text: &str) -> Result<Self, SwitchKeyError> {
        let no_key = || SwitchKeyError(text.to_owned());
        let (kind, name) = text.split_once(':').ok_or_else(no_key)?;
        let mut kinds = SwitchKind::ALL.into_iter();
        let kind = kinds.find(|k| k.name() == kind).ok_or_else(no_key)?;
        if name.trim().is_empty() {
            return Err(no_key());
        }
        Ok(Self::new(kind, name))
    }
}

impl TryFrom<String> for SwitchKey {
    type Error = SwitchKeyError;

    fn try_from(text: String) -> Result<Self, SwitchKeyError> {
        text.parse()
    }
}

/// The changed switches in words, `All on` for none: `J1 absent, +3V3_SD off`
pub fn describe(set: &SwitchSet) -> String {
    if set.is_empty() {
        return ALL_ON.to_owned();
    }
    let words: Vec<String> = set.iter().map(SwitchKey::changed).collect();
    words.join(", ")
}

/// The boards of a design and which of them are taken off
#[derive(Clone, Debug)]
pub struct LinkedBoards<'a> {
    /// The design with every board attached
    pub design: &'a Design,
    /// The boards that are off, those that went with another one too
    pub detached: BTreeSet<String>,
}

impl<'a> LinkedBoards<'a> {
    /// Every board of the design attached
    pub fn attached(design: &'a Design) -> Self {
        Self {
            design,
            detached: BTreeSet::new(),
        }
    }

    /// The boards that are off once those of `set` are detached, with the ones linked through them
    pub fn gone(&self, set: &SwitchSet) -> BTreeSet<String> {
        let boards = set.iter().filter(|key| key.kind == SwitchKind::Board);
        let names: BTreeSet<&str> = boards.map(|key| key.name.as_str()).collect();
        let gone = system::gone_with(self.design, &names).into_iter();
        gone.map(|id| self.design.board(id).name.clone()).collect()
    }

    /// The linked boards by name; the first board is the host and has no switch
    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.design.boards.iter().skip(1).map(|b| b.name.as_str())
    }

    fn is_linked(&self, name: &str) -> bool {
        let named = |board: erc_model::BoardId| self.design.board(board).name == name;
        let mut links = self.design.links.iter();
        self.names().any(|n| n == name) && links.any(|l| named(l.a.0) || named(l.b.0))
    }
}

/// A named state of the project file by the switches and nets of a board
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub changed: SwitchSet,
    pub volts: BTreeMap<NetId, Span>,
    /// What the state names that the design does not have, one message each; the rest of it holds
    pub unknown: Vec<String>,
    /// What the state says that the circuit does not do, such as a rail that another supply keeps on
    pub contradictions: Vec<String>,
}

/// The switches of a circuit by their keys: which cause of a power state each one stands for
#[derive(Debug)]
pub struct Switchboard<'a> {
    states: &'a PowerStates,
    tree: &'a PowerTree,
    board: &'a Board,
    graph: Graph<'a>,
    linked: &'a LinkedBoards<'a>,
    sources: BTreeMap<&'a str, PartId>,
    supplies: BTreeMap<String, &'a SwitchedSupply>,
    /// Every net by each name it goes by on the boards it joins
    nets: BTreeMap<&'a str, NetId>,
}

impl<'a> Switchboard<'a> {
    /// The switches that the analysis of the graph's board knows; it may be several linked boards joined into one
    pub fn new(
        states: &'a PowerStates,
        tree: &'a PowerTree,
        graph: Graph<'a>,
        linked: &'a LinkedBoards<'a>,
    ) -> Self {
        let board = graph.board;
        let first_rail = |s: &SwitchedSupply| {
            let rail = s.rails.first();
            rail.map(|net| primary_name(&board.net(*net).name))
        };
        let mut supplies = BTreeMap::new();
        for supply in &states.switched {
            let Some(rail) = first_rail(supply) else {
                continue;
            };
            let same = states
                .switched
                .iter()
                .filter(|s| first_rail(s) == Some(rail));
            let name = if same.count() > 1 {
                let pin = board.pin(supply.driver);
                format!(
                    "{rail} via {}.{}",
                    board.part(pin.part).designator,
                    pin.number
                )
            } else {
                rail.to_owned()
            };
            supplies.insert(name, supply);
        }
        let sources = states.sources.iter();
        let nets = board.nets.iter().enumerate();
        Self {
            states,
            tree,
            board,
            graph,
            linked,
            sources: sources
                .map(|s| (board.part(s.part).designator.as_str(), s.part))
                .collect(),
            supplies,
            nets: nets
                .flat_map(|(i, net)| {
                    let names = net.name.split(JOIN);
                    names.map(move |name| (name, NetId::from_index(i)))
                })
                .collect(),
        }
    }

    /// Every switch: the linked boards, the sources, the supplies
    pub fn keys(&self) -> SwitchSet {
        let boards = self
            .linked
            .names()
            .filter(|name| self.linked.is_linked(name));
        let boards = boards.map(SwitchKey::board);
        let sources = self.sources.keys().map(|name| SwitchKey::source(*name));
        let supplies = self.supplies.keys().map(SwitchKey::supply);
        boards.chain(sources).chain(supplies).collect()
    }

    /// The switches changed in [`OFF`]: every source absent
    pub fn off(&self) -> SwitchSet {
        self.sources
            .keys()
            .map(|name| SwitchKey::source(*name))
            .collect()
    }

    /// The switch that goes by `name`. A supply goes by any rail that it alone takes down; a net that no driver takes
    /// down is a supply of its own, off as the project says.
    pub fn find(&self, kind: SwitchKind, name: &str) -> Option<SwitchKey> {
        match kind {
            SwitchKind::Board => self.linked.is_linked(name).then(|| SwitchKey::board(name)),
            SwitchKind::Source => {
                let is_source = self.sources.contains_key(name);
                is_source.then(|| SwitchKey::source(name))
            }
            SwitchKind::Supply => {
                if self.supplies.contains_key(name) {
                    return Some(SwitchKey::supply(name));
                }
                let net = self.net(name)?;
                let takes_down = |supply: &SwitchedSupply| {
                    let off = BTreeSet::from([Cause::SwitchedOff(supply.driver)]);
                    supply.rails.contains(&net) && !self.states.off_by(net, &off).is_empty()
                };
                let mut drivers = self.supplies.iter().filter(|(_, s)| takes_down(s));
                match (drivers.next(), drivers.next()) {
                    (Some((key, _)), None) => Some(SwitchKey::supply(key)),
                    _ => Some(SwitchKey::supply(primary_name(&self.board.net(net).name))),
                }
            }
        }
    }

    /// Whether a linked board is taken off this circuit
    pub(crate) fn is_detached(&self) -> bool {
        !self.linked.detached.is_empty()
    }

    /// Whether changing `keys` does something in the state with the switches of `set` changed: they are in it, and
    /// none is without effect there because another one took its supply away. A linked board always does something.
    pub(crate) fn has_effect(&self, keys: &SwitchSet, set: &SwitchSet) -> bool {
        let (keys, causes) = (self.causes(keys), self.causes(set));
        let is_masked = |cause: &Cause| {
            let others = self.states.taken_by(&BTreeSet::from([*cause]), &causes);
            !others.is_empty()
        };
        keys.is_subset(&causes) && !keys.iter().any(is_masked)
    }

    /// The net that goes by `name` on one of the boards
    pub fn net(&self, name: &str) -> Option<NetId> {
        self.nets.get(name).copied()
    }

    /// What a switch changes in a power state; `None` for a linked board, which takes its parts along, and for a key
    /// the design does not have
    pub fn cause(&self, key: &SwitchKey) -> Option<Cause> {
        let name = key.name.as_str();
        match key.kind {
            SwitchKind::Board => None,
            SwitchKind::Source => self.sources.get(name).map(|part| Cause::Absent(*part)),
            SwitchKind::Supply => match self.supplies.get(name) {
                Some(supply) => Some(Cause::SwitchedOff(supply.driver)),
                None => self.net(name).map(Cause::Stated),
            },
        }
    }

    /// The causes of the switches of a set, without the boards
    pub fn causes(&self, set: &SwitchSet) -> BTreeSet<Cause> {
        set.iter().filter_map(|key| self.cause(key)).collect()
    }

    /// The switch behind a cause; `None` where a part has no known control
    pub fn key(&self, cause: Cause) -> Option<SwitchKey> {
        match cause {
            Cause::Absent(part) => Some(match self.board.open.get(&part) {
                Some(linked) => SwitchKey::board(linked),
                None => SwitchKey::source(&self.board.part(part).designator),
            }),
            Cause::SwitchedOff(pin) => {
                let mut supplies = self.supplies.iter();
                let found = supplies.find(|(_, supply)| supply.driver == pin);
                found.map(|(name, _)| SwitchKey::supply(name))
            }
            Cause::Stated(net) => Some(SwitchKey::supply(primary_name(&self.board.net(net).name))),
            Cause::Unclear(_) => None,
        }
    }

    /// The boards that are off once those of `set` are detached
    pub fn gone(&self, set: &SwitchSet) -> BTreeSet<String> {
        self.linked.gone(set)
    }

    /// The power state with the switches of `set` changed, as far as this circuit has them; a detached board needs the
    /// circuit without it
    pub fn state(
        &self,
        name: String,
        set: &SwitchSet,
        volts: &BTreeMap<NetId, Span>,
    ) -> PowerState {
        let causes = self.causes(set);
        self.states
            .state(name, causes, volts, self.tree, self.graph)
    }

    /// What a named state says of a net that its own switches contradict
    pub(crate) fn contradictions(&self, named: &Named, off: &BTreeSet<String>) -> Vec<String> {
        let state = self.state(named.name.clone(), &named.changed, &named.volts);
        let name = |net: &NetId| primary_name(&self.board.net(*net).name);
        let volts = named.volts.keys().filter(|net| state.is_off(**net));
        let volts = volts.map(|net| format!("{} has a voltage and is off in the state", name(net)));
        let on = off
            .iter()
            .filter_map(|n| self.net(n))
            .filter(|net| state.is_on(*net));
        let on = on.map(|net| format!("{} stays on: another supply feeds it", name(&net)));
        volts.chain(on).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reads_back_from_its_text() {
        for key in [
            SwitchKey::board("sensor@A"),
            SwitchKey::source("sensor@A/J1"),
            SwitchKey::supply("/PWR/a:b"),
        ] {
            assert_eq!(key.to_string().parse(), Ok(key));
        }
    }

    #[test]
    fn a_text_without_kind_or_name_is_refused() {
        for text in ["J1", "part:J1", "source:", "supply: "] {
            assert!(text.parse::<SwitchKey>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_set_is_told_in_words() {
        let set = SwitchSet::from([SwitchKey::supply("+3V3_SD"), SwitchKey::source("J1")]);
        assert_eq!(describe(&set), "J1 absent, +3V3_SD off");
        assert_eq!(describe(&SwitchSet::new()), ALL_ON);
    }
}
