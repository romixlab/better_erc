//! What the facts about a board ([`crate::project_file::stated_facts`]) do to the checks (CFG-15).
//!
//! - **Who says so.** Each check states it beside its code, in [`Check::fact_rules`](crate::Check::fact_rules): the
//!   facts it follows, what each does, and why. The check's page is written from it. A check that states nothing
//!   follows no fact.
//! - **Toned down** is one severity lower, however many facts hold. The finding stays, with the facts that lowered it
//!   ([`Finding::toned_down`](crate::Finding::toned_down)), and the report counts it.
//! - **Damage.** A check says in the same place whether its findings can mean damage. Those of one that says nothing
//!   can, and keep their severity. So does every error.
//! - **Budgets.** A leakage check takes its budget from `leakage`, else from `power` ([`Ctx::budget`]). One that is
//!   more generous than the default removes nothing: what lies between the two is toned down.
//! - **`[checks]` wins.** A severity or a budget that the project sets for a check holds, whatever the facts say.
//! - **Linked boards.** A finding on the joined boards follows a fact when it holds for each board that the finding is
//!   about. A connector that a linked board is on is judged with the parts of that board, never as one to a host.

mod host;
mod stale;

pub(crate) use host::{are_to_host, host_connectors, leads_to_host};
pub(crate) use stale::contradictions;

use crate::ctx::Ctx;
use crate::finding::SubjectRef;
use crate::meta::{CheckMeta, Severity};
use crate::project_file::intent::Intent;
use crate::project_file::stated_facts::{Leakage, PowerSource, Stage};
use erc_model::system::JOIN;
use erc_model::{PartId, Provenance};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Something about the board that a check follows
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    /// `stage = "study"`
    Study,
    /// `host_board = true`
    HostBoard,
    /// `leakage = "very_low"` on a board with a battery
    LowLeakageBattery,
    /// What `leakage`, else `power`, allows the board to draw at rest
    Supply,
    /// `mounting`, whatever it is
    Mounting,
}

impl Fact {
    pub const ALL: [Fact; 5] = [
        Fact::Study,
        Fact::HostBoard,
        Fact::LowLeakageBattery,
        Fact::Supply,
        Fact::Mounting,
    ];

    /// The keys of `[intent]` it is read from
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Fact::Study => &["stage"],
            Fact::HostBoard => &["host_board"],
            Fact::LowLeakageBattery => &["power", "leakage"],
            Fact::Supply => &["leakage", "power"],
            Fact::Mounting => &["mounting"],
        }
    }

    /// The fact as a page names it, in Markdown
    pub fn title(self) -> &'static str {
        match self {
            Fact::Study => "`stage = \"study\"`",
            Fact::HostBoard => "`host_board = true`",
            Fact::LowLeakageBattery => "`leakage = \"very_low\"` with a `battery` in `power`",
            Fact::Supply => "`leakage`, else `power`",
            Fact::Mounting => "`mounting`",
        }
    }

    fn holds(self, intent: &Intent) -> bool {
        match self {
            Fact::Study => intent.stage == Some(Stage::Study),
            Fact::HostBoard => intent.host_board == Some(true),
            Fact::LowLeakageBattery => {
                let power = intent.power.as_ref();
                intent.leakage == Some(Leakage::VeryLow)
                    && power.is_some_and(|p| p.contains(&PowerSource::Battery))
            }
            Fact::Supply => intent.leakage.is_none() && is_unlimited(intent),
            Fact::Mounting => intent.mounting.is_some(),
        }
    }

    /// What the project file says that makes it hold: `stage = "study"`
    fn stated(self, intent: &Intent) -> String {
        let keys = match self {
            Fact::Supply => &["power"],
            _ => self.keys(),
        };
        let texts: Vec<String> = keys.iter().filter_map(|k| intent.fact_text(k)).collect();
        texts.join(" and ")
    }
}

/// Whether every source of the board gives as much as it takes
fn is_unlimited(intent: &Intent) -> bool {
    let power = intent.power.as_ref();
    power.is_some_and(|p| p.iter().all(|s| s.is_unlimited()))
}

/// Whether a check's findings can mean damage or danger: the check's own word on it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    /// They can: every finding keeps its severity
    Possible,
    /// They can, but not at a connector to a host board, for this reason
    UnlessHost(&'static str),
    /// They cannot, for this reason
    Never(&'static str),
}

/// What a fact does to a check
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// One severity lower: every finding, or those that the check points out
    /// ([`FindingBuilder::follows`](crate::finding::FindingBuilder::follows)), which `only` says in words
    ToneDown { only: Option<&'static str> },
    /// Another value of a setting
    Budget(Budget),
}

/// The values a budget has in place of its default
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// The setting it is
    pub param: &'static str,
    /// With `leakage = "very_low"`: a tighter one
    pub very_low: f64,
    /// With power from `mains`, `usb` or `external` alone: a more generous one, `None` where the default stays
    pub unlimited: Option<f64>,
}

/// A fact that a check follows
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follows {
    pub fact: Fact,
    pub effect: Effect,
    /// Why, for the check's page: a clause
    pub reason: &'static str,
}

impl Follows {
    /// Every finding of the check is toned down
    pub const fn toned(fact: Fact, reason: &'static str) -> Follows {
        Follows {
            fact,
            effect: Effect::ToneDown { only: None },
            reason,
        }
    }

    /// The findings that the check points out are toned down; `only` says which: `at a connector to the host`
    pub const fn toned_where(fact: Fact, only: &'static str, reason: &'static str) -> Follows {
        Follows {
            fact,
            effect: Effect::ToneDown { only: Some(only) },
            reason,
        }
    }

    /// A setting whose value is another one with [`Fact::Supply`]
    pub const fn budget(budget: Budget, reason: &'static str) -> Follows {
        Follows {
            fact: Fact::Supply,
            effect: Effect::Budget(budget),
            reason,
        }
    }
}

/// What the facts about a board do to a check
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FactRules {
    pub damage: Damage,
    pub follows: &'static [Follows],
}

impl FactRules {
    /// A check that follows no fact
    pub const NONE: FactRules = FactRules {
        damage: Damage::Possible,
        follows: &[],
    };

    fn budget(&self, param: &str) -> Option<&'static Budget> {
        self.follows.iter().find_map(|f| match &f.effect {
            Effect::Budget(budget) if budget.param == param => Some(budget),
            _ => None,
        })
    }
}

/// Why a finding is less severe than its check rates it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TonedDown {
    /// The severity without the facts
    pub from: Severity,
    /// The facts that lowered it, as the project file states them: `host_board = true`
    pub by: Vec<String>,
}

impl TonedDown {
    /// `warning without host_board = true`
    pub fn text(&self) -> String {
        format!("{} without {}", self.from.name(), self.facts())
    }

    /// The facts in one line
    pub fn facts(&self) -> String {
        self.by.join(" and ")
    }
}

/// The intent of a linked board, for what the boards joined into one are judged with
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkedIntent {
    pub intent: Intent,
    /// The project file it is from
    pub file: Option<String>,
}

/// The linked board that an item of the joined boards is on, by the item's name; `None` for the host's
fn linked_intent<'c>(
    linked: &'c BTreeMap<String, LinkedIntent>,
    name: &str,
) -> Option<&'c LinkedIntent> {
    let name = name.strip_prefix('#').unwrap_or(name);
    linked.iter().find_map(|(board, intent)| {
        let rest = name.strip_prefix(board.as_str())?;
        rest.starts_with('/').then_some(intent)
    })
}

/// The intents of the boards that a finding on these subjects is about
fn intents<'c>(cx: &Ctx<'c>, subjects: &[SubjectRef]) -> Vec<&'c Intent> {
    let config = cx.config();
    if config.linked_intents.is_empty() {
        return vec![&config.intent];
    }
    let mut out: Vec<&Intent> = Vec::new();
    // A joined net is of every board it joins
    for name in subjects.iter().flat_map(|s| s.name.split(JOIN)) {
        let of = linked_intent(&config.linked_intents, name);
        let of = of.map_or(&config.intent, |linked| &linked.intent);
        if !out.contains(&of) {
            out.push(of);
        }
    }
    if out.is_empty() {
        out.push(&config.intent);
    }
    out
}

/// The severity of a finding with the facts of its boards, and why it is lower than `severity`; `follows` are the
/// facts the check says it follows here
pub(crate) fn rate(
    cx: &Ctx,
    meta: &CheckMeta,
    severity: Severity,
    subjects: &[SubjectRef],
    follows: &[Fact],
) -> (Severity, Option<TonedDown>) {
    let plain = (severity, None);
    let config = cx.config();
    let lower = match severity {
        Severity::Warning => Severity::Suggestion,
        Severity::Suggestion => Severity::Info,
        Severity::Error | Severity::Info => return plain,
    };
    if config.severity.contains_key(meta.id) {
        return plain;
    }
    let intents = intents(cx, subjects);
    if intents.iter().any(|i| i.facts().is_empty()) {
        return plain;
    }
    let Some(check) = crate::meta::check(meta.id) else {
        return plain;
    };
    let rules = check.fact_rules();
    let mut by: Vec<String> = Vec::new();
    for rule in rules.follows {
        let is_meant = match rule.effect {
            Effect::ToneDown { only: None } => true,
            Effect::ToneDown { only: Some(_) } | Effect::Budget(_) => follows.contains(&rule.fact),
        };
        let is_safe = match rules.damage {
            Damage::Possible => false,
            Damage::UnlessHost(_) => rule.fact == Fact::HostBoard && follows.contains(&rule.fact),
            Damage::Never(_) => true,
        };
        if !is_meant || !is_safe || !intents.iter().all(|i| rule.fact.holds(i)) {
            continue;
        }
        for intent in &intents {
            let stated = rule.fact.stated(intent);
            if !by.contains(&stated) {
                by.push(stated);
            }
        }
    }
    if by.is_empty() {
        return plain;
    }
    let from = severity;
    (lower, Some(TonedDown { from, by }))
}

/// What a check may let pass
#[derive(Clone, Debug)]
pub(crate) struct Allowed {
    /// The budget
    pub value: f64,
    /// Where the check starts to report: the budget, or the default where the budget is more generous. A finding
    /// between the two follows [`Fact::Supply`].
    pub reported: f64,
    pub source: Provenance,
}

impl Ctx<'_> {
    /// The budget `name` of a check for `part`: what the project sets, else what `leakage` and then `power` of the
    /// part's board give, else the default
    ///
    /// # Panics
    ///
    /// When the check declares no param `name`.
    pub(crate) fn budget(&self, meta: &CheckMeta, name: &str, part: PartId) -> Allowed {
        let config = self.config();
        let value = self.param(meta, name);
        let plain = Allowed {
            value,
            reported: value,
            source: self.param_source(meta, name),
        };
        if config
            .params
            .contains_key(&crate::ctx::param_key(meta, name))
        {
            return plain;
        }
        let designator = &self.board().part(part).designator;
        let linked = linked_intent(&config.linked_intents, designator);
        let (intent, file) = match linked {
            Some(linked) => (&linked.intent, &linked.file),
            None => (&config.intent, &config.file),
        };
        if intent.leakage.is_none() && !is_unlimited(intent) {
            return plain;
        }
        let rules = crate::meta::check(meta.id).map(|c| c.fact_rules());
        let Some(budget) = rules.and_then(|r| r.budget(name)) else {
            return plain;
        };
        let source = |key: &str| Provenance::ProjectFile {
            file: file.clone().unwrap_or_default(),
            key: format!("intent.{key}"),
        };
        match (intent.leakage, budget.unlimited) {
            (Some(Leakage::VeryLow), _) => Allowed {
                value: budget.very_low,
                reported: budget.very_low,
                source: source("leakage"),
            },
            (Some(Leakage::Normal), _) => Allowed {
                source: source("leakage"),
                ..plain
            },
            (None, Some(unlimited)) => Allowed {
                value: unlimited,
                reported: value,
                source: source("power"),
            },
            (None, None) => plain,
        }
    }
}

/// What a report says of the findings that facts lowered: how many each lowered, by the facts
pub(crate) fn count<'f>(
    findings: impl IntoIterator<Item = &'f crate::Finding>,
) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for toned in findings.into_iter().filter_map(|f| f.toned_down.as_ref()) {
        *out.entry(toned.facts()).or_default() += 1;
    }
    out
}

#[cfg(test)]
mod tests;
