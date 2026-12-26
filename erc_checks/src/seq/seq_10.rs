//! `SEQ-10` Switch that no listed power state changes

use crate::meta::*;
use crate::project_file::states;
use crate::states::{SwitchKey, SwitchKind, SwitchSet, Switchboard};
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::power_states::{ALL_ON, Cause, Level, PowerState};
use erc_model::{NetId, PartId, Subject, natural_cmp};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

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

fn rails(cx: &Ctx) -> Vec<NetId> {
    let nets = (0..cx.board().nets.len()).map(NetId::from_index);
    nets.filter(|net| cx.power().is_rail(*net)).collect()
}

/// `nets` by name
fn sorted(cx: &Ctx, mut nets: Vec<NetId>) -> Vec<NetId> {
    nets.sort_by(|a, b| natural_cmp(net_name(cx, *a), net_name(cx, *b)));
    nets
}

/// The switches no listed state changes with effect. One that by itself gives every rail the level it has in a listed
/// state is covered by that state: the only source by Off, a connector that brings nothing by All on.
fn untouched(cx: &Ctx, nets: &[NetId]) -> Vec<Untouched> {
    let switches = cx.switchboard();
    let mut left = switches.keys();
    for state in states::named(cx.config(), &switches) {
        let gone = switches.gone(&state.changed);
        left.retain(|key| match key.kind {
            SwitchKind::Board => !gone.contains(&key.name),
            _ => {
                let key = SwitchSet::from([key.clone()]);
                !(key.is_subset(&state.changed) && switches.has_effect(&key, &state.changed))
            }
        });
    }
    let states = cx.power_states();
    let volts = BTreeMap::new();
    // A rail no source is known for tells no check anything while the switch is changed
    let is_same = |listed: &PowerState, changed: &PowerState| {
        let known = |net: &&NetId| changed.level(**net) != Some(Level::Unknown);
        let mut known = nets.iter().filter(known);
        known.all(|net| listed.level(*net) == changed.level(*net))
    };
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
        let rails = sorted(cx, nets.iter().copied().filter(goes).collect());
        Some(Untouched { key, rails })
    });
    shown.collect()
}

/// Switches that only together take rails down
struct Together {
    switches: SwitchSet,
    rails: Vec<NetId>,
}

impl Together {
    /// `J1 + J4 absent together (takes down +VIN)`, `J1 absent + +5V_AUX off together (takes down +5V)`
    fn words(&self, cx: &Ctx) -> String {
        let kinds: BTreeSet<SwitchKind> = self.switches.iter().map(|k| k.kind).collect();
        let changed = match kinds.first() {
            Some(kind) if kinds.len() == 1 => {
                let names: Vec<&str> = self.switches.iter().map(|k| k.name.as_str()).collect();
                format!("{} {}", names.join(" + "), kind.changed())
            }
            _ => {
                let each: Vec<String> = self.switches.iter().map(SwitchKey::changed).collect();
                each.join(" + ")
            }
        };
        let rails: Vec<&str> = self.rails.iter().map(|n| net_name(cx, *n)).collect();
        format!("{changed} together (takes down {})", rails.join(", "))
    }
}

/// A smallest part of `all` that takes a rail down, the first ones of `all` left out where they can be; `None` when not
/// even all of them do
fn enough(all: &[SwitchKey], is_off: impl Fn(&SwitchSet) -> bool) -> Option<SwitchSet> {
    let mut left: SwitchSet = all.iter().cloned().collect();
    if !is_off(&left) {
        return None;
    }
    // One that does it alone, which is the usual case, ends the search
    let mut alone = all.iter().map(|key| SwitchSet::from([key.clone()]));
    if let Some(one) = alone.find(&is_off) {
        return Some(one);
    }
    for key in all {
        let mut fewer = left.clone();
        fewer.remove(key);
        if is_off(&fewer) {
            left = fewer;
        }
    }
    Some(left)
}

/// The switches that take a rail down only together, where no listed state has all of them changed and another rail
/// stays on: for each rail the sources, and the supplies, with sources where those alone do not do it. Never a search
/// over combinations.
fn together(cx: &Ctx, nets: &[NetId]) -> Vec<Together> {
    let switches = cx.switchboard();
    let volts = BTreeMap::new();
    let state = |set: &SwitchSet| switches.state(String::new(), set, &volts);
    // The rails ask for much the same sets
    let seen: RefCell<HashMap<SwitchSet, PowerState>> = RefCell::default();
    let is_off_with = |set: &SwitchSet, net: NetId| {
        let mut seen = seen.borrow_mut();
        if let Some(known) = seen.get(set) {
            return known.is_off(net);
        }
        let found = state(set);
        let is_off = found.is_off(net);
        seen.insert(set.clone(), found);
        is_off
    };
    let usual = state(&SwitchSet::new());
    let of_kind = |kind| -> Vec<SwitchKey> {
        let keys = switches.keys().into_iter();
        keys.filter(|key| key.kind == kind).collect()
    };
    let (sources, supplies) = (of_kind(SwitchKind::Source), of_kind(SwitchKind::Supply));
    let both: Vec<SwitchKey> = sources.iter().chain(&supplies).cloned().collect();
    let mut sets: BTreeMap<SwitchSet, Vec<NetId>> = BTreeMap::new();
    for net in nets.iter().filter(|net| !usual.is_off(**net)) {
        let is_off = |set: &SwitchSet| is_off_with(set, *net);
        let by_supplies = enough(&supplies, is_off).or_else(|| enough(&both, is_off));
        let found: BTreeSet<SwitchSet> = enough(&sources, is_off)
            .into_iter()
            .chain(by_supplies)
            .collect();
        for set in found.into_iter().filter(|set| set.len() > 1) {
            sets.entry(set).or_default().push(*net);
        }
    }
    let named = states::named(cx.config(), &switches);
    let shown = sets.into_iter().filter_map(|(set, fed)| {
        let mut named = named.iter();
        if named.any(|s| set.is_subset(&s.changed) && switches.has_effect(&set, &s.changed)) {
            return None;
        }
        let without = state(&set);
        nets.iter()
            .any(|net| without.is_on(*net))
            .then(|| Together {
                switches: set,
                rails: sorted(cx, fed),
            })
    });
    shown.collect()
}

/// Rails behind a part without a known control
struct Unclear {
    words: String,
    /// The keys that turn them off
    keys: Vec<SwitchKey>,
    /// What the words name
    items: Vec<Subject>,
}

/// Whether a rail reaches anything but `part` and capacitors. The core supply a chip makes for itself does not: no
/// state of the product turns it off by itself.
fn leaves(cx: &Ctx, net: NetId, part: PartId) -> bool {
    let mut pins = cx.board().net(net).pins.iter();
    pins.any(|pin| {
        let other = cx.board().pin(*pin).part;
        other != part && !cx.classes().get(other).is_capacitor()
    })
}

/// The rails that a part without a known control may switch
fn unclear(cx: &Ctx) -> Vec<Unclear> {
    let b = cx.board();
    let parts = cx.power_states().unclear_switches().into_iter();
    let shown = parts.filter_map(|(part, nets)| {
        let is_shown = |net: &NetId| cx.power().is_rail(*net) && leaves(cx, *net, part);
        let nets = nets.into_iter().filter(is_shown);
        let nets: Vec<NetId> = nets.collect();
        let mut rails: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
        rails.sort_by(|a, b| natural_cmp(a, b));
        let words = format!(
            "{} behind {} off",
            and_list(&rails),
            b.part(part).designator
        );
        let keys = rails.iter().map(|rail| SwitchKey::supply(*rail)).collect();
        let nets = nets.iter().map(|net| Subject::Net(cx.board_id, *net));
        let items = std::iter::once(Subject::Part(cx.board_id, part)).chain(nets);
        (!rails.is_empty()).then(|| Unclear {
            words,
            keys,
            items: items.collect(),
        })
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
        let switches = cx.switchboard();
        // The list of states is judged once, on the product with every board
        if switches.is_detached() {
            return Vec::new();
        }
        let nets = rails(cx);
        let left = untouched(cx, &nets);
        let together = together(cx, &nets);
        let unclear = unclear(cx);
        if left.is_empty() && together.is_empty() && unclear.is_empty() {
            return Vec::new();
        }
        let mut words: Vec<String> = left.iter().map(|switch| switch.words(cx)).collect();
        let mut f = cx.finding(&META).subject(Subject::Board(cx.board_id));
        for Untouched { key, rails } in &left {
            f = f.input("switch", key.changed());
            let rails = rails.iter().map(|net| Subject::Net(cx.board_id, *net));
            let named = items(cx, &switches, key).into_iter().chain(rails);
            f = named.fold(f, |f, s| f.related(s));
        }
        let mut keys: Vec<SwitchKey> = left.iter().map(|s| s.key.clone()).collect();
        for group in &together {
            let said = group.words(cx);
            f = f.input("switch", &said);
            let changed = group
                .switches
                .iter()
                .flat_map(|key| items(cx, &switches, key));
            let rails = group
                .rails
                .iter()
                .map(|net| Subject::Net(cx.board_id, *net));
            f = changed.chain(rails).fold(f, |f, s| f.related(s));
            words.push(said);
            let more = group.switches.iter().filter(|key| !keys.contains(key));
            let more: Vec<SwitchKey> = more.cloned().collect();
            keys.extend(more);
        }
        for rails in unclear {
            f = f.input("switch", &rails.words);
            f = rails.items.into_iter().fold(f, |f, s| f.related(s));
            words.push(rails.words);
            keys.extend(rails.keys);
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let line = keys.first().map(example).unwrap_or_default();
        let keys: Vec<String> = keys.iter().map(SwitchKey::to_string).collect();
        let keys = keys.join(" ");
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
    fn a_rail_without_a_known_source_makes_no_state_of_its_own() {
        // Without J1 +5V is off, and nothing says what brings the other rails
        let run = |name| report_with(&Seq10, name, &crate::RunOptions::default()).findings;
        assert!(run("rail-5_zener_shunt").is_empty());
        // A second connector keeps a rail on: that is not Off
        assert!(!run("io-11_line_switches").is_empty());
    }

    #[test]
    fn a_rail_that_leaves_its_chip_is_named_with_its_key() {
        let mut design = design("pin-3_unprotected_outputs");
        let run = |design: &erc_model::Design| {
            let opts = crate::RunOptions::default();
            crate::run_with(&[&Seq10], design, &opts).unwrap().findings
        };
        let found = run(&design);
        assert!(found[0].message.contains("+3V3_EXT behind U3 off"));
        let fix = found[0].fix.as_deref().unwrap_or_default();
        assert!(fix.contains("supply:+3V3_EXT"), "{fix}");

        // Without its connector the rail ends at the chip that makes it
        let b = &mut design.boards[0];
        let net = b.nets.iter().position(|n| n.name == "+3V3_EXT").unwrap();
        let (own, others) = b.nets[net]
            .pins
            .iter()
            .partition(|p| b.part(b.pin(**p).part).designator == "U3");
        b.nets[net].pins = own;
        let others: Vec<erc_model::PinId> = others;
        for pin in others {
            b.pins[pin.index()].net = None;
        }
        let found = run(&design);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn sources_that_only_together_take_a_rail_are_named_as_one() {
        // Either connector keeps +5V on, and other connectors +3V3
        let run = |states: &str| {
            let file = ProjectFile::parse("t.berc.toml", states).unwrap();
            let opts = crate::RunOptions {
                config: file.config,
                ..crate::RunOptions::default()
            };
            report_with(&Seq10, "conn-15_debug_pinouts", &opts).findings
        };
        let found = run("");
        assert_eq!(found.len(), 1, "{found:?}");
        let message = &found[0].message;
        let group = "J10 + J11 absent together (takes down +5V)";
        assert!(message.contains(group), "{message}");
        let fix = found[0].fix.as_deref().unwrap_or_default();
        assert!(fix.contains("source:J10 source:J11"), "{fix}");
        let found = run("[states.target_only]\nabsent = [\"J10\", \"J11\"]\n");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn two_sources_whose_loss_is_off_are_quiet() {
        let name = "boot-1_floating_boot_pin";
        let report = report_with(&Seq10, name, &crate::RunOptions::default());
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    #[test]
    fn a_board_with_all_its_states_is_quiet() {
        let states = "[states.sleep]\noff = [\"+3V3_SENS\"]\nabsent = [\"J1\"]\n\
                      [states.bench]\nabsent = [\"BT1\"]\n";
        assert!(messages(states).is_empty());
    }
}
