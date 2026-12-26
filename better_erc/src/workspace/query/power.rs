//! The power view: what brings each rail up, what it supplies, and which rails are off in the chosen state.

use super::{Named, On, Selection, Supply, SwitchOff};
use crate::workspace::ProjectName;
use crate::workspace::states::{ProjectState, SwitchKey};
use erc_analysis::feed::SourceKind;
use erc_analysis::power_states::{Cause, Control, Feed, PowerSource};
use erc_analysis::power_tree::{Converter, ConverterKind, Span};
use erc_model::{NetId, Provenance};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The supplies of one circuit: linked boards are one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerGraph {
    pub project: ProjectName,
    /// The board, or the project's board with those linked to it
    pub name: String,
    /// The state of the product the levels are of
    pub state: ProjectState,
    /// Where power enters: connectors and batteries
    pub sources: Vec<PowerSourceRow>,
    /// The parts that make one rail from another
    pub converters: Vec<ConverterRow>,
    /// What brings a net up from another one: converters, switches, diodes and passive links. Those between nets that
    /// power never reaches are left out.
    pub feeds: Vec<FeedRow>,
    /// Every rail and every other net that power reaches in some state
    pub rails: Vec<RailRow>,
}

/// A connector or battery that brings power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSourceRow {
    pub part: Named,
    pub kind: SourceKind,
    pub rails: Vec<Named>,
    /// The switch that has it absent
    pub switch: Option<SwitchKey>,
}

/// A regulator, charger or load switch
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConverterRow {
    pub part: Named,
    pub kind: ConverterKind,
    pub inputs: Vec<Named>,
    pub output: Option<Named>,
    pub enable: Option<Named>,
}

/// A part that brings one net up from another
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedRow {
    pub part: Named,
    pub from: Named,
    pub to: Named,
    /// The enable, gate or base that switches it
    pub enable: Option<Named>,
    pub control: FeedControl,
    /// The switch of the supply it passes on; `None` when no driver switches it
    pub switch: Option<SwitchKey>,
    /// What says so (`rule ...`), with the reason when the control is not known
    pub because: String,
}

/// When a feed passes power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "when")]
pub enum FeedControl {
    Always,
    Never,
    /// While all `rails` are on
    RailsOn {
        rails: Vec<Named>,
    },
    /// While not all `rails` are on
    RailsOff {
        rails: Vec<Named>,
    },
    /// While a pin holds its line high
    High {
        driver: Named,
    },
    /// While a pin holds its line low
    Low {
        driver: Named,
    },
    Unknown,
}

/// A net that carries a supply
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RailRow {
    pub net: Named,
    /// The boards it runs on
    pub boards: Vec<String>,
    /// Its nominal voltage: in the state where the project gives one for it, else with everything on
    pub volts: Option<f64>,
    /// Its lowest and highest voltage with the nominal one
    pub span: Option<Span>,
    /// What states the voltage (`sch`: its name; `project`, `derived`)
    pub volts_from: Option<String>,
    /// Whether it is on in the state
    pub supply: Supply,
    /// The switches that take it down, or why none does
    pub switch_off: SwitchOff,
    /// The parts it supplies
    pub loads: Vec<Named>,
}

/// What says when a feed passes power: every control of it, the one that the row shows first
fn because(feed: &Feed) -> String {
    let mut out = feed.control.source.to_string();
    let mut others: Vec<String> = Vec::new();
    feed.each_control(&mut |_, control| {
        let args = control.source.args().join(" ");
        if control != &feed.control && !out.ends_with(&args) && !others.contains(&args) {
            others.push(args);
        }
    });
    for other in others {
        out = format!("{out}; {other}");
    }
    out
}

impl Selection {
    /// The supplies of each circuit with a selected board, whole: power does not end at a board's edge
    pub fn power(&self) -> Vec<PowerGraph> {
        let circuits = self.projects.iter().flat_map(|s| s.circuits());
        circuits.map(|on| on.power_graph()).collect()
    }
}

impl On<'_> {
    fn power_graph(&self) -> PowerGraph {
        let analyses = &self.circuit.analyses;
        let states = &analyses.power_states;
        let feed_ends = states.feeds.iter().flat_map(|f| [f.from, f.to]);
        let mut nets: BTreeSet<NetId> = analyses.power.rails.keys().copied().collect();
        nets.extend(feed_ends.filter(|n| self.level(*n).is_some()));
        PowerGraph {
            project: self.selected.snapshot.project.clone(),
            name: self.circuit.on().name.clone(),
            state: self.selected.state.clone(),
            sources: states.sources.iter().map(|s| self.source(s)).collect(),
            converters: analyses
                .power_tree
                .converters
                .iter()
                .map(|c| self.converter(c))
                .collect(),
            feeds: states
                .feeds
                .iter()
                .filter(|f| nets.contains(&f.from) && nets.contains(&f.to))
                .map(|f| self.feed(f))
                .collect(),
            rails: nets.into_iter().map(|n| self.rail(n)).collect(),
        }
    }

    pub(super) fn nets(&self, nets: &BTreeSet<NetId>) -> Vec<Named> {
        nets.iter().map(|n| self.net(*n)).collect()
    }

    fn source(&self, s: &PowerSource) -> PowerSourceRow {
        PowerSourceRow {
            part: self.part(s.part),
            kind: s.kind,
            rails: self.nets(&s.nets),
            switch: self.levels.keys.get(&Cause::Absent(s.part)).cloned(),
        }
    }

    fn converter(&self, c: &Converter) -> ConverterRow {
        ConverterRow {
            part: self.part(c.part),
            kind: c.kind,
            inputs: self.nets(&c.inputs),
            output: c.output.map(|n| self.net(n)),
            enable: c.enable.map(|p| self.pin(p)),
        }
    }

    fn feed(&self, f: &Feed) -> FeedRow {
        let control = match &f.control.value {
            Control::Always => FeedControl::Always,
            Control::Never => FeedControl::Never,
            Control::Unknown => FeedControl::Unknown,
            Control::Rails { rails, inverted } => {
                let rails = self.nets(rails);
                if *inverted {
                    FeedControl::RailsOff { rails }
                } else {
                    FeedControl::RailsOn { rails }
                }
            }
            Control::Driven { driver, high, .. } => {
                let driver = self.pin(*driver);
                if *high {
                    FeedControl::High { driver }
                } else {
                    FeedControl::Low { driver }
                }
            }
        };
        let switch = match &f.control.value {
            Control::Driven { driver, .. } => {
                let keys = &self.levels.keys;
                keys.get(&Cause::SwitchedOff(*driver)).cloned()
            }
            _ => None,
        };
        FeedRow {
            switch,
            part: self.part(f.part),
            from: self.net(f.from),
            to: self.net(f.to),
            enable: f.enable.map(|p| self.pin(p)),
            control,
            because: because(f),
        }
    }

    fn rail(&self, net: NetId) -> RailRow {
        let tree = &self.circuit.analyses.power_tree;
        let design = &self.selected.snapshot.design;
        let voltage = self.voltage(net);
        let board = self.circuit.on();
        let loads: BTreeMap<_, _> = tree
            .loads
            .get(&net)
            .into_iter()
            .flatten()
            .map(|pin| board.pin(*pin).part)
            .map(|part| (part, self.part(part)))
            .collect();
        let boards: BTreeSet<_> = self.circuit.members(net).iter().map(|m| m.0).collect();
        RailRow {
            net: self.net(net),
            boards: boards
                .into_iter()
                .map(|b| design.board(b).name.clone())
                .collect(),
            volts: voltage.map(|(span, _)| span.nominal),
            span: voltage.map(|(span, _)| span),
            volts_from: voltage.map(|(_, source)| source.kind().to_owned()),
            supply: self.supply(net).unwrap_or_else(|| Supply::Unknown {
                reason: "no power state is known".to_owned(),
                causes: Vec::new(),
            }),
            switch_off: self.switch_off(net),
            loads: loads.into_values().collect(),
        }
    }

    /// The voltage of a net and what states it: the state's own where the project gives one, else the usual one. None
    /// behind a protector that opened at the voltage of the state.
    pub(super) fn voltage(&self, net: NetId) -> Option<(Span, &Provenance)> {
        let state = &self.levels.power;
        let of_state = state.voltage(net).zip(state.source.as_ref());
        let tree = &self.circuit.analyses.power_tree;
        let usual = || tree.voltage(net).map(|v| (v.value.0, &v.source));
        of_state.or_else(|| usual().filter(|_| state.has_usual_voltage(net)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Control, Feed, because};
    use erc_analysis::power_states::Term;
    use erc_model::{Fact, NetId, PartId, PinId, Provenance};

    #[test]
    fn a_feed_of_two_enables_gives_the_reason_of_both() {
        let control = |rule: &str, control| {
            let rule = rule.to_owned();
            Fact::new(control, Provenance::Derived { rule })
        };
        let level = |pin, control| Term::Level {
            pin: Some(PinId(pin)),
            control,
        };
        let first = control("U2.1 drives U1.3 (EN1)", Control::Never);
        let second = control("U1.4 (EN2) follows +5V", Control::Always);
        let mut feed = Feed {
            part: PartId(0),
            from: NetId(0),
            to: NetId(1),
            enable: Some(PinId(3)),
            bias: None,
            control: first.clone(),
            terms: None,
        };
        assert_eq!(because(&feed), "derived U2.1 drives U1.3 (EN1)");
        feed.terms = Some(Term::All(vec![level(3, first), level(4, second)]));
        assert_eq!(
            because(&feed),
            "derived U2.1 drives U1.3 (EN1); U1.4 (EN2) follows +5V"
        );
    }
}
