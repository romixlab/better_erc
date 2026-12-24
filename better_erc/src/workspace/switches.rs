//! The list of a project's switches, each with what it takes down by itself.

use super::query::Named;
use super::snapshot::{Circuit, Snapshot};
use super::states::{Switch, SwitchKey, SwitchKind, SwitchSet};
use erc_analysis::power_states::{Cause, Level, PowerState};
use erc_checks::states::Switchboard;
use erc_model::system::primary_name;
use erc_model::{BoardId, NetId, PartId, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The boards, sources and supplies of a snapshot, each kind in natural order. A linked board means an analysis of the
/// product without it, so this is work for the thread that loads.
pub(super) fn list(snapshot: &Snapshot) -> Vec<Switch> {
    let product = &snapshot.product;
    let linked = product.linked(BTreeSet::new());
    let mut found: BTreeMap<SwitchKey, Switch> = BTreeMap::new();
    let keys = product.keys();
    for circuit in snapshot.circuits.iter() {
        let of = Of {
            snapshot,
            circuit,
            board: circuit.switchboard(&linked),
        };
        for key in &keys {
            let switch = match key.kind {
                SwitchKind::Board => of.linked_board(key),
                SwitchKind::Source | SwitchKind::Supply => of.own_switch(key),
            };
            let Some(switch) = switch else { continue };
            // Boards without a link between them may use a designator each: one switch for both
            match found.get_mut(key) {
                None => {
                    found.insert(key.clone(), switch);
                }
                Some(known) => {
                    known.own.extend(switch.own);
                    known.rails.extend(switch.rails);
                    known.unsure.extend(switch.unsure);
                    known.parts.extend(switch.parts);
                }
            }
        }
    }
    let mut all: Vec<Switch> = found.into_values().collect();
    all.sort_by(|a, b| {
        let by_name = || natural_cmp(&a.key.name, &b.key.name);
        a.key.kind.cmp(&b.key.kind).then_with(by_name)
    });
    all
}

/// The nets and parts that lose their supply
#[derive(Default)]
struct Lost {
    rails: Vec<Named>,
    unsure: Vec<Named>,
    parts: BTreeSet<PartId>,
}

/// A circuit with every board attached and its switches
struct Of<'a> {
    snapshot: &'a Snapshot,
    circuit: &'a Circuit,
    board: Switchboard<'a>,
}

impl Of<'_> {
    fn net(&self, net: NetId) -> Named {
        self.snapshot.named_net(self.circuit, net)
    }

    fn parts(&self, parts: impl IntoIterator<Item = PartId>) -> Vec<Named> {
        let parts = parts.into_iter();
        let mut parts: Vec<Named> = parts
            .map(|part| self.snapshot.named_part(self.circuit, part))
            .collect();
        parts.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        parts
    }

    /// What a source or a supply takes down
    fn own_switch(&self, key: &SwitchKey) -> Option<Switch> {
        let cause = self.board.cause(key)?;
        let after = self.board.state(
            key.changed(),
            &SwitchSet::from([key.clone()]),
            &BTreeMap::new(),
        );
        let lost = self.lost(|net| after.level(net));
        let analyses = &self.circuit.analyses;
        let states = &analyses.power_states;
        let is_rail = |net: &NetId| analyses.power.is_rail(*net);
        let (item, own) = match cause {
            Cause::Absent(part) | Cause::Unclear(part) => {
                let mut sources = states.sources.iter();
                let nets = sources.find(|s| s.part == part).map(|s| &s.nets);
                let nets = nets.into_iter().flatten().copied().filter(is_rail);
                let item = self.snapshot.named_part(self.circuit, part);
                (item, nets.collect())
            }
            Cause::SwitchedOff(driver) => {
                let mut supplies = states.switched.iter();
                let nets = supplies.find(|s| s.driver == driver).map(|s| &s.rails);
                let item = self.snapshot.named_pin(self.circuit, driver);
                (item, nets.cloned().unwrap_or_default())
            }
            Cause::Stated(net) => (self.net(net), vec![net]),
        };
        let own: Vec<NetId> = own;
        let label = match key.kind {
            SwitchKind::Supply if !own.is_empty() => {
                let names = own.iter().map(|net| &self.circuit.on().net(*net).name);
                names
                    .map(|n| primary_name(n))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            _ => key.name.clone(),
        };
        Some(Switch {
            key: key.clone(),
            label,
            item,
            own: own.into_iter().map(|net| self.net(net)).collect(),
            rails: lost.rails,
            unsure: lost.unsure,
            parts: self.parts(lost.parts),
            boards: Vec::new(),
        })
    }

    /// What goes with a linked board: its own parts and rails, and what it supplied elsewhere
    fn linked_board(&self, key: &SwitchKey) -> Option<Switch> {
        let product = &self.snapshot.product;
        let gone = product.gone(&SwitchSet::from([key.clone()]));
        let boards = self.snapshot.design.boards.iter().enumerate();
        let gone_ids: BTreeSet<BoardId> = boards
            .filter(|(_, b)| gone.contains(&b.name))
            .map(|(i, _)| BoardId::from_index(i))
            .collect();
        let is_gone = |board: &BoardId| gone_ids.contains(board);
        let left: Arc<Vec<Circuit>> = product.without(&gone);
        let left = left.first()?;
        let after: &PowerState = left.resting()?;
        let level = |net: NetId| {
            let members = self.circuit.members(net).iter();
            let still = members.filter(|(board, _)| !is_gone(board));
            let mut still = still.filter_map(|(board, net)| left.net(*board, *net));
            still.next().and_then(|net| after.level(net))
        };
        let mut lost = self.lost(level);
        let circuit = self.circuit;
        for part in circuit.view().components() {
            let origin = circuit.origin(Subject::Part(circuit.board, part));
            if is_gone(&origin.board()) {
                lost.parts.insert(part);
            }
        }
        let rails = circuit.analyses.power.rails.keys();
        let own = rails.filter(|net| circuit.members(**net).iter().all(|m| is_gone(&m.0)));
        let named_board = |id: BoardId| {
            Some(Named {
                item: self.snapshot.item(Subject::Board(id))?,
                name: self.snapshot.design.board(id).name.clone(),
            })
        };
        let mut boards: Vec<Named> = gone_ids.iter().filter_map(|id| named_board(*id)).collect();
        boards.sort_by_key(|b| b.name != key.name);
        Some(Switch {
            key: key.clone(),
            label: key.name.clone(),
            item: boards.first()?.clone(),
            own: own.map(|net| self.net(*net)).collect(),
            rails: lost.rails,
            unsure: lost.unsure,
            parts: self.parts(lost.parts),
            boards,
        })
    }

    /// The rails that are on in the usual position and off, or not known to be on, afterwards; and the parts on them
    fn lost(&self, after: impl Fn(NetId) -> Option<Level>) -> Lost {
        let mut lost = Lost::default();
        let analyses = &self.circuit.analyses;
        let Some(resting) = self.circuit.resting() else {
            return lost;
        };
        let rails = analyses.power.rails.keys();
        for net in rails.copied().filter(|net| resting.is_on(*net)) {
            match after(net) {
                Some(Level::On) => {}
                Some(Level::Unknown) => lost.unsure.push(self.net(net)),
                Some(Level::Off) | None => {
                    lost.rails.push(self.net(net));
                    let pins = analyses.power_tree.loads.get(&net).into_iter().flatten();
                    let parts = pins.map(|pin| self.circuit.on().pin(*pin).part);
                    lost.parts.extend(parts);
                }
            }
        }
        for rails in [&mut lost.rails, &mut lost.unsure] {
            rails.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        }
        lost
    }
}
