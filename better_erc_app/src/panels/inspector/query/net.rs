//! What the nets query does not tell of a net: what states its voltage.

use super::Place;
use crate::panels::inspector::source::Source;
use better_erc::analysis::power::{name_voltage, named_voltages};
use better_erc::analysis::power_tree::{Span, VoltageBy};
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::model::{NetId, Subject};
use better_erc::workspace::query::{Named, NetDetail, NetFacts};
use better_erc::workspace::{Item, Snapshot};

/// A voltage that something states for a net
#[derive(Clone, Debug)]
pub(crate) struct Statement {
    pub span: Span,
    /// What states it (`the net's name`, `the output of`)
    pub by: &'static str,
    /// The part or rail that `by` is about
    pub item: Option<Named>,
    pub source: Source,
    /// The one berc goes by
    pub is_used: bool,
}

/// What the nets query does not tell of a net
#[derive(Debug)]
pub(crate) struct NetMore {
    /// Every voltage stated for it, the one berc goes by first
    pub stated: Vec<Statement>,
    /// What the project file says; why it cannot say anything about this net
    pub in_file: Result<InFile, String>,
    /// `None` for a net whose board is taken off in the state shown
    pub facts: Option<NetFacts>,
}

/// A net in the project file
#[derive(Debug)]
pub(crate) struct InFile {
    /// The name the file has it under
    pub net: String,
    /// `None`: the file states none
    pub voltage: Option<NetVoltage>,
}

/// The project file knows a net that runs over linked boards by its name on the first of them
pub(super) fn in_file(snapshot: &Snapshot, net: &NetDetail) -> Result<InFile, String> {
    let first = net.row.members.first().unwrap_or(&net.row.net.item);
    let Item::Net(name) = &first.item else {
        return Err("The net has no name".to_owned());
    };
    let is_own = snapshot.board_of(first).is_some_and(|b| snapshot.is_own(b));
    if !is_own {
        let board = &first.board.name;
        return Err(format!(
            "The net is on {board}, a linked board: its own project file states the voltage"
        ));
    }
    let file = snapshot.project_file.as_ref();
    let facts = file.and_then(|f| f.config.nets.get(&name.name));
    Ok(InFile {
        net: name.name.clone(),
        voltage: facts.and_then(|f| f.voltage),
    })
}

impl Place<'_> {
    /// Every voltage stated for a net of the circuit, the one berc goes by first; for a signal the level its name states
    pub(super) fn statements(&self, net: NetId) -> Vec<Statement> {
        let Some(facts) = self.circuit.analyses.power_tree.voltages.get(&net) else {
            return self.level(net).into_iter().collect();
        };
        let used = facts.resolve();
        let mut out: Vec<Statement> = facts
            .iter()
            .map(|fact| {
                let (span, by) = fact.value;
                let (by, item) = self.by(net, by);
                Statement {
                    span,
                    by,
                    item,
                    source: Source::of(fact),
                    is_used: used.is_some_and(|u| std::ptr::eq(u, fact)),
                }
            })
            .collect();
        out.sort_by_key(|s| !s.is_used);
        out
    }

    pub(super) fn used(&self, net: NetId) -> Option<Statement> {
        self.statements(net).into_iter().find(|s| s.is_used)
    }

    /// The level that a signal's name states (`DATA_5V`)
    fn level(&self, net: NetId) -> Option<Statement> {
        let fact = self.circuit.analyses.power.levels.get(&net)?;
        Some(Statement {
            span: Span {
                min: fact.value,
                nominal: fact.value,
                max: fact.value,
            },
            by: "the net's name, as the level of the signal",
            item: None,
            source: Source::of(fact),
            is_used: true,
        })
    }

    /// The net of a board whose name gives a joined net its voltage; `None` for a net of one board
    fn naming_member(&self, net: NetId) -> Option<Named> {
        let members = self.circuit.members(net);
        if members.len() < 2 {
            return None;
        }
        let name = &self.circuit.on().net(net).name;
        let (given, volts) = *named_voltages(name, false).first()?;
        let (board, own) = members.iter().find(|(board, own)| {
            let own = &self.selected.snapshot.design.board(*board).net(*own).name;
            name_voltage(own, false) == Some(volts) && given.ends_with(own.trim_start_matches('/'))
        })?;
        let item = self.selected.snapshot.item(Subject::Net(*board, *own))?;
        Some(Named {
            item,
            name: given.to_owned(),
        })
    }

    /// What states the voltage of `net`, and the item it is read from
    fn by(&self, net: NetId, by: VoltageBy) -> (&'static str, Option<Named>) {
        let board = self.circuit.on();
        let part = |id| {
            let item = self.item(Subject::Part(self.circuit.board, id))?;
            let name = board.part(id).designator.clone();
            Some(Named { item, name })
        };
        match by {
            VoltageBy::Project => ("the project file", None),
            VoltageBy::Name => ("the net's name", self.naming_member(net)),
            VoltageBy::FixedOutput(id) => ("the output of", part(id)),
            VoltageBy::Divider(id) => ("the feedback divider of", part(id)),
            VoltageBy::Passed(net) => {
                let item = self.item(Subject::Net(self.circuit.board, net));
                let name = board.net(net).name.clone();
                ("the rail", item.map(|item| Named { item, name }))
            }
        }
    }
}
