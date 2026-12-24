//! `SEQ-10` Switch that no listed power state changes

use crate::meta::*;
use crate::project_file::states;
use crate::states::{SwitchKey, SwitchKind, SwitchSet, Switchboard};
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::power_states::{ALL_ON, Cause, PowerState};
use erc_model::{NetId, Subject, natural_cmp};
use std::collections::BTreeMap;

pub struct Seq10;

static META: CheckMeta = CheckMeta {
    id: "SEQ-10",
    category: "SEQ",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

/// A switch no listed state changes
struct Untouched {
    key: SwitchKey,
    /// The rails that are off with this switch alone changed, by name. Empty for a linked board, which takes its parts
    /// along.
    rails: Vec<NetId>,
}

impl Untouched {
    /// The switch in words, with the rails besides its own: `J1 absent (takes down +5V, +3V3)`
    fn words(&self, cx: &Ctx) -> String {
        let changed = self.key.changed();
        let rails: Vec<&str> = self.rails.iter().map(|n| net_name(cx, *n)).collect();
        match rails.is_empty() || rails == [self.key.name.as_str()] {
            true => changed,
            false => format!("{changed} (takes down {})", rails.join(", ")),
        }
    }
}

fn net_name<'a>(cx: &Ctx<'a>, net: NetId) -> &'a str {
    &cx.board().net(net).name
}

/// The switches no listed state changes. One that by itself gives every rail the level it has in a listed state
/// is covered by that state: the only source by Off, a connector that brings nothing by All on.
fn untouched(cx: &Ctx) -> Vec<Untouched> {
    let switches = cx.switchboard();
    let mut left = switches.keys();
    for state in states::named(cx.config(), &switches) {
        let gone = switches.gone(&state.changed);
        left.retain(|key| {
            let is_gone = key.kind == SwitchKind::Board && gone.contains(&key.name);
            !is_gone && !state.changed.contains(key)
        });
    }
    let states = cx.power_states();
    let volts = BTreeMap::new();
    let rails = (0..cx.board().nets.len()).map(NetId::from_index);
    let rails: Vec<NetId> = rails.filter(|net| cx.power().is_rail(*net)).collect();
    let is_same = |a: &PowerState, b: &PowerState| rails.iter().all(|r| a.level(*r) == b.level(*r));
    let usual = switches.state(ALL_ON.to_owned(), &SwitchSet::new(), &volts);
    let shown = left.into_iter().filter_map(|key| {
        if key.kind == SwitchKind::Board {
            return Some(Untouched {
                key,
                rails: Vec::new(),
            });
        }
        let changed = switches.state(key.changed(), &SwitchSet::from([key.clone()]), &volts);
        if states.states.iter().any(|s| is_same(s, &changed)) {
            return None;
        }
        let goes = |net: &NetId| changed.is_off(*net) && !usual.is_off(*net);
        let mut rails: Vec<NetId> = rails.iter().copied().filter(goes).collect();
        rails.sort_by(|a, b| natural_cmp(net_name(cx, *a), net_name(cx, *b)));
        Some(Untouched { key, rails })
    });
    shown.collect()
}

/// The rails that a part without a known control may switch, in words, with what the words name
fn unclear(cx: &Ctx) -> Vec<(String, Vec<Subject>)> {
    let b = cx.board();
    let parts = cx.power_states().unclear_switches().into_iter();
    let shown = parts.filter_map(|(part, nets)| {
        let nets = nets.into_iter().filter(|net| cx.power().is_rail(*net));
        let nets: Vec<NetId> = nets.collect();
        let mut rails: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
        rails.sort_by(|a, b| natural_cmp(a, b));
        let words = format!(
            "{} behind {} off",
            and_list(&rails),
            b.part(part).designator
        );
        let nets = nets.iter().map(|net| Subject::Net(cx.board_id, *net));
        let items = std::iter::once(Subject::Part(cx.board_id, part)).chain(nets);
        (!rails.is_empty()).then(|| (words, items.collect()))
    });
    shown.collect()
}

/// What a switch goes by: a part, or a net and, where several drivers switch rails of that name, the driver's pin.
/// Nothing for a linked board.
fn items(cx: &Ctx, switches: &Switchboard, key: &SwitchKey) -> Vec<Subject> {
    let part = |part| vec![Subject::Part(cx.board_id, part)];
    let net = |net| Subject::Net(cx.board_id, net);
    match switches.cause(key) {
        None => Vec::new(),
        Some(Cause::Absent(p) | Cause::Unclear(p)) => part(p),
        Some(Cause::Stated(n)) => vec![net(n)],
        Some(Cause::SwitchedOff(driver)) => {
            let mut supplies = cx.power_states().switched.iter();
            let rails = supplies.find(|s| s.driver == driver).map(|s| &s.rails);
            let first = rails.and_then(|rails| rails.first()).map(|n| net(*n));
            first
                .into_iter()
                .chain([Subject::Pin(cx.board_id, driver)])
                .collect()
        }
    }
}

/// The line of the project file that adds a state with this switch changed
fn example(key: &SwitchKey) -> String {
    let name = toml::Value::from(key.name.as_str());
    format!("{} = [{name}]", key.kind.table_key())
}

impl Check for Seq10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per board: the linked boards, sources and supplies that are in their usual position in every
    /// listed state but Off, so no check has looked at the product without them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let left = untouched(cx);
        let unclear = unclear(cx);
        if left.is_empty() && unclear.is_empty() {
            return Vec::new();
        }
        let switches = cx.switchboard();
        let mut words: Vec<String> = left.iter().map(|switch| switch.words(cx)).collect();
        let mut f = cx.finding(&META).subject(Subject::Board(cx.board_id));
        for Untouched { key, rails } in &left {
            f = f.input("switch", key.changed());
            let rails = rails.iter().map(|net| Subject::Net(cx.board_id, *net));
            let named = items(cx, &switches, key).into_iter().chain(rails);
            f = named.fold(f, |f, s| f.related(s));
        }
        for (rails, items) in unclear {
            f = f.input("switch", &rails);
            f = items.into_iter().fold(f, |f, s| f.related(s));
            words.push(rails);
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let keys: Vec<String> = left.iter().map(|s| s.key.to_string()).collect();
        let (keys, line) = match left.first() {
            Some(first) => (keys.join(" "), example(&first.key)),
            None => ("supply:RAIL".to_owned(), "off = [\"RAIL\"]".to_owned()),
        };
        vec![
            f.message(format!(
                "no listed state has {}: no check looks at the product like that",
                and_list(&words)
            ))
            .fix(format!(
                "for each combination the product is used in, `berc states set NAME {keys}` with only the switches \
                 that are changed in it; in the project file it is [states.NAME] with {line}"
            ))
            .build(),
        ]
    }
}

inventory::submit!(Registered(&Seq10));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;
    use crate::testing::{design, report_with};

    fn messages(states: &str) -> Vec<String> {
        let file = ProjectFile::parse("t.berc.toml", states).unwrap();
        let opts = crate::RunOptions {
            config: file.config,
            ..crate::RunOptions::default()
        };
        let report = report_with(&Seq10, "seq-10_product_states", &opts);
        report.findings.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn every_switch_is_named_until_a_state_changes_it() {
        assert!(!design("seq-10_product_states").boards.is_empty());
        let all = messages("");
        assert_eq!(all.len(), 1, "{all:?}");
        for switch in [
            "BT1 absent (takes down +VBAT)",
            "J1 absent (takes down +5V_USB)",
            "+3V3_SENS off",
        ] {
            assert!(all[0].contains(switch), "{all:?}");
        }
        let rest = messages("[states.sleep]\noff = [\"+3V3_SENS\"]\n");
        assert!(!rest[0].contains("+3V3_SENS"), "{rest:?}");
        assert!(rest[0].contains("J1 absent"), "{rest:?}");
    }

    #[test]
    fn a_switch_with_the_levels_of_a_listed_state_is_covered() {
        // One source: without it the board is in the state Off
        for name in ["boot-8_waiting_hubs", "dbg-13_watched_input"] {
            let report = report_with(&Seq10, name, &crate::RunOptions::default());
            assert!(report.findings.is_empty(), "{name}: {:?}", report.findings);
        }
        // Without its second connector every rail is on as before; without the first, one rail stays on
        let report = report_with(&Seq10, "dbg-5_silent_flags", &crate::RunOptions::default());
        let message = &report.findings[0].message;
        assert!(message.contains("J1 absent"), "{message}");
        assert!(!message.contains("J2"), "{message}");
    }

    #[test]
    fn a_board_with_all_its_states_is_quiet() {
        let states = "[states.sleep]\noff = [\"+3V3_SENS\"]\nabsent = [\"J1\"]\n\
                      [states.bench]\nabsent = [\"BT1\"]\n";
        assert!(messages(states).is_empty());
    }
}
