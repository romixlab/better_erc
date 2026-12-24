//! `SEQ-10` Switch that no listed power state changes

use crate::meta::*;
use crate::project_file::states;
use crate::states::{SwitchKey, SwitchKind, SwitchSet, Switchboard};
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::power_states::Cause;
use erc_model::{NetId, Subject, natural_cmp};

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

/// The switches no listed state changes. All sources are absent together in the state Off, so one of several counts
/// only where a named state has it absent.
fn untouched(cx: &Ctx) -> SwitchSet {
    let switches = cx.switchboard();
    let mut left = switches.keys();
    let off = switches.off();
    if off.len() == 1 {
        left.retain(|key| !off.contains(key));
    }
    for state in states::named(cx.config(), &switches) {
        let gone = switches.gone(&state.changed);
        left.retain(|key| {
            let is_gone = key.kind == SwitchKind::Board && gone.contains(&key.name);
            !is_gone && !state.changed.contains(key)
        });
    }
    left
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

/// The switches in words, those of a kind together: `J1 and J2 absent`
fn grouped(left: &SwitchSet) -> Vec<String> {
    let of = |kind: SwitchKind| {
        let keys = left.iter().filter(|key| key.kind == kind);
        let mut names: Vec<&str> = keys.map(|key| key.name.as_str()).collect();
        names.sort_by(|a, b| natural_cmp(a, b));
        (!names.is_empty()).then(|| format!("{} {}", and_list(&names), kind.changed()))
    };
    SwitchKind::ALL.into_iter().filter_map(of).collect()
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
        let mut words = grouped(&left);
        let mut f = cx.finding(&META).subject(Subject::Board(cx.board_id));
        for key in &left {
            f = f.input("switch", key.changed());
            f = items(cx, &switches, key)
                .into_iter()
                .fold(f, |f, s| f.related(s));
        }
        for (rails, items) in unclear {
            f = f.input("switch", &rails);
            f = items.into_iter().fold(f, |f, s| f.related(s));
            words.push(rails);
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let line = left
            .first()
            .map_or_else(|| "off = [\"RAIL\"]".to_owned(), example);
        vec![
            f.message(format!(
                "no listed state has {}: no check looks at the product like that",
                and_list(&words)
            ))
            .fix(format!(
                "for each combination the product is used in, a table such as [states.NAME] with {line} in the \
                 project file, or `berc states set`"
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
        for switch in ["BT1 and J1 absent", "+3V3_SENS off"] {
            assert!(all[0].contains(switch), "{all:?}");
        }
        let rest = messages("[states.sleep]\noff = [\"+3V3_SENS\"]\n");
        assert!(!rest[0].contains("+3V3_SENS"), "{rest:?}");
        assert!(rest[0].contains("J1 absent"), "{rest:?}");
    }

    #[test]
    fn a_board_with_all_its_states_is_quiet() {
        let states = "[states.sleep]\noff = [\"+3V3_SENS\"]\nabsent = [\"J1\"]\n\
                      [states.bench]\nabsent = [\"BT1\"]\n";
        assert!(messages(states).is_empty());
    }
}
