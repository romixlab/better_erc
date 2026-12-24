//! States and switches in the few words a bar or a row has room for.

use better_erc::model::system::primary_name;
use better_erc::workspace::query::Named;
use better_erc::workspace::states::{ProjectState, Switch, SwitchKey, SwitchKind};
use std::collections::{BTreeMap, BTreeSet};

/// The state with every switch in its usual position
pub(crate) const EVERYTHING_ON: &str = "Everything on";

/// A state: its name, else what is switched, a kind with several switches as their number
pub(crate) fn state(state: &ProjectState) -> String {
    if let Some(name) = &state.name {
        return name.clone();
    }
    let kinds = SwitchKind::ALL.into_iter().filter_map(|kind| {
        let of_kind: Vec<&SwitchKey> = state.changed.iter().filter(|k| k.kind == kind).collect();
        match of_kind.as_slice() {
            [] => None,
            [one] => Some(changed(one)),
            many => Some(format!(
                "{} {} {}",
                many.len(),
                plural(kind),
                kind.changed()
            )),
        }
    });
    let kinds: Vec<String> = kinds.collect();
    if kinds.is_empty() {
        EVERYTHING_ON.to_owned()
    } else {
        kinds.join(", ")
    }
}

/// Every changed switch of a state, for a hover
pub(crate) fn all_changed<'a>(keys: impl IntoIterator<Item = &'a SwitchKey>) -> String {
    let words: Vec<String> = keys.into_iter().map(changed).collect();
    words.join(", ")
}

/// A switch out of its usual position: `J1 absent`
pub(crate) fn changed(key: &SwitchKey) -> String {
    format!("{} {}", key_name(key), key.kind.changed())
}

/// A switch in its usual position: `J1 present`
pub(crate) fn usual(key: &SwitchKey) -> String {
    format!("{} {}", key_name(key), usual_position(key.kind))
}

pub(super) fn usual_position(kind: SwitchKind) -> &'static str {
    match kind {
        SwitchKind::Board => "attached",
        SwitchKind::Source => "present",
        SwitchKind::Supply => "on",
    }
}

pub(super) fn plural(kind: SwitchKind) -> &'static str {
    match kind {
        SwitchKind::Board => "boards",
        SwitchKind::Source => "sources",
        SwitchKind::Supply => "supplies",
    }
}

fn key_name(key: &SwitchKey) -> String {
    match key.kind {
        SwitchKind::Supply => rail(&key.name),
        SwitchKind::Board | SwitchKind::Source => key.name.clone(),
    }
}

/// A rail without the sheets it is drawn on; with the linked board it is on, if the name says one
pub(crate) fn rail(name: &str) -> String {
    let own = primary_name(name);
    // A net of a sheet starts with the slash, so what is before one is a board
    let (board, net) = match own.split_once('/') {
        Some((board, net)) if !board.is_empty() => (Some(board), net),
        _ => (None, own),
    };
    let last = plain(net.rsplit('/').next().unwrap_or(net));
    match board {
        Some(board) => format!("{board}/{last}"),
        None => last,
    }
}

/// A net's name without `KiCad`'s escape for a slash
pub(super) fn plain(name: &str) -> String {
    name.replace("{slash}", "/")
}

/// The short names of the rails of a project; a rail that shares its short name with another keeps its sheets
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RailNames {
    shared: BTreeSet<String>,
}

impl RailNames {
    pub(super) fn of<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut known: BTreeMap<String, &str> = BTreeMap::new();
        let mut shared = BTreeSet::new();
        for name in names {
            let own = primary_name(name);
            let short = rail(own);
            if known.insert(short.clone(), own).is_some_and(|o| o != own) {
                shared.insert(short);
            }
        }
        Self { shared }
    }

    pub(super) fn short(&self, name: &str) -> String {
        let short = rail(name);
        if self.shared.contains(&short) {
            plain(primary_name(name))
        } else {
            short
        }
    }

    /// The nets by their short names
    pub(super) fn all(&self, nets: &[Named]) -> Vec<Named> {
        let short = |net: &Named| Named {
            item: net.item.clone(),
            name: self.short(&net.name),
        };
        nets.iter().map(short).collect()
    }

    /// What a switch is called: a supply by the rails it switches itself
    pub(super) fn label(&self, switch: &Switch) -> String {
        if switch.key.kind != SwitchKind::Supply {
            return switch.label.clone();
        }
        if switch.own.is_empty() {
            return self.short(&switch.key.name);
        }
        let rails: Vec<String> = switch.own.iter().map(|n| self.short(&n.name)).collect();
        rails.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(keys: &[SwitchKey]) -> ProjectState {
        ProjectState::of(keys.iter().cloned().collect())
    }

    #[test]
    fn a_state_is_said_in_a_few_words() {
        assert_eq!(state(&ProjectState::default()), "Everything on");
        let some = of(&[
            SwitchKey::board("sensor@A"),
            SwitchKey::supply("+3V3_SD"),
            SwitchKey::supply("/Power/+1V8_SD"),
        ]);
        assert_eq!(state(&some), "sensor@A detached, 2 supplies off");
        let one = of(&[SwitchKey::supply("/Power/+1V8_SD")]);
        assert_eq!(state(&one), "+1V8_SD off");
        let named = ProjectState {
            name: Some("Sleep".to_owned()),
            ..some
        };
        assert_eq!(state(&named), "Sleep");
    }

    #[test]
    fn a_rail_is_said_without_its_sheets() {
        assert_eq!(rail("+3V3"), "+3V3");
        assert_eq!(rail("/Power/Buck/VOUT"), "VOUT");
        assert_eq!(rail("/A{slash}B/V{slash}2"), "V/2");
        assert_eq!(rail("sensor@A//Power/VOUT"), "sensor@A/VOUT");
        assert_eq!(rail("+3V3 = sensor/+3V3"), "+3V3");
    }

    #[test]
    fn rails_of_one_short_name_keep_their_sheets() {
        let names = RailNames::of(["/A/VOUT", "/B/VOUT", "/B/VREF", "/B/VREF = x/VREF"]);
        assert_eq!(names.short("/A/VOUT"), "/A/VOUT");
        assert_eq!(names.short("/B/VOUT"), "/B/VOUT");
        assert_eq!(names.short("/B/VREF"), "VREF");
    }
}
