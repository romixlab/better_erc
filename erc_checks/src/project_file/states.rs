//! `[states.NAME]`: a state of the product by its name (NET-29), such as sleep or a removed battery: the switches that
//! are changed in it and the voltages of the rails that differ.
//!
//! ```toml
//! [states.sleep]
//! description = "Firmware stops the sensors"
//! detached = ["display"]
//! absent = ["BT1"]
//! off = ["+3V3_SENS"]
//! voltages = { "+3V3" = 1.8, VBAT = { min = 3.0, max = 4.2 } }
//! ```
//!
//! Every switch the state does not name is in its usual position, and what the others take down follows from the
//! schematic.

use super::nets::{NetVoltage, toml_key};
use super::{ProjectFileError, Reader, kind, read_voltage};
use crate::ctx::Config;
use crate::states::{ALL_ON, Named, OFF, SwitchKind, SwitchSet, Switchboard};
use erc_analysis::power_states::GivenState;
use erc_model::Provenance;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use toml::Value;

/// The table of the project file
pub const TABLE: &str = "states";

/// How many states a project may name: each is checked, and each set of detached boards is a run of its own
const STATES_MAX: usize = 64;

/// The table that named states before NET-29
pub(super) const OLD_TABLE: &str = "power_states";

/// One state as the project file gives it, everything by name
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StateDef {
    /// What the state is, for people
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The linked boards that are taken off
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub detached: BTreeSet<String>,
    /// The connectors and batteries that bring no power
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub absent: BTreeSet<String>,
    /// The rails that are switched off
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<String>,
    /// The rails whose voltage differs from the one with everything on
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voltages: BTreeMap<String, NetVoltage>,
}

impl StateDef {
    /// The table that writes these switches down
    pub fn of(changed: &SwitchSet) -> StateDef {
        let mut def = StateDef::default();
        for key in changed {
            def.names_mut(key.kind).insert(key.name.clone());
        }
        def
    }

    /// The names of one kind of switch that the state changes
    pub fn names(&self, kind: SwitchKind) -> &BTreeSet<String> {
        match kind {
            SwitchKind::Board => &self.detached,
            SwitchKind::Source => &self.absent,
            SwitchKind::Supply => &self.off,
        }
    }

    fn names_mut(&mut self, kind: SwitchKind) -> &mut BTreeSet<String> {
        match kind {
            SwitchKind::Board => &mut self.detached,
            SwitchKind::Source => &mut self.absent,
            SwitchKind::Supply => &mut self.off,
        }
    }
}

impl SwitchKind {
    /// The key of a `[states.NAME]` table that lists the switches of this kind
    pub fn table_key(self) -> &'static str {
        match self {
            SwitchKind::Board => "detached",
            SwitchKind::Source => "absent",
            SwitchKind::Supply => "off",
        }
    }
}

/// Every `[states.NAME]` table
pub(super) fn read(
    r: &mut Reader,
    v: &Value,
    states: &mut BTreeMap<String, StateDef>,
) -> Result<(), ProjectFileError> {
    let tables = r.table(TABLE, v)?;
    if tables.len() > STATES_MAX {
        return Err(r.err(
            TABLE,
            format!("{} states, {STATES_MAX} at most", tables.len()),
        ));
    }
    for (name, v) in tables {
        let path = format!("{TABLE}.{}", toml_key(name));
        if name.trim().is_empty() {
            return Err(r.err(&path, "a state needs a name"));
        }
        if let Some(own) = [ALL_ON, OFF]
            .iter()
            .find(|own| own.eq_ignore_ascii_case(name.trim()))
        {
            let why = format!("every project has the state {own} already: take another name");
            return Err(r.err(&path, why));
        }
        let state = read_one(r, &path, v)?;
        states.insert(name.clone(), state);
    }
    Ok(())
}

/// The error for a `[power_states.NAME]` table: how to write it now
pub(super) fn old_table(r: &Reader, v: &Value) -> ProjectFileError {
    let names = v.as_table().into_iter().flat_map(|t| t.keys());
    let name = names.map(|n| toml_key(n)).next();
    let name = name.unwrap_or_else(|| "NAME".to_owned());
    r.err(
        OLD_TABLE,
        format!(
            "write [{TABLE}.{name}]: `off` lists the rails a switch takes down, `absent` the connectors and batteries, \
             `detached` the linked boards; a rail at 0 V goes into `off`"
        ),
    )
}

fn read_one(r: &mut Reader, path: &str, v: &Value) -> Result<StateDef, ProjectFileError> {
    let mut state = StateDef::default();
    for (key, v) in r.table(path, v)? {
        let path = format!("{path}.{}", toml_key(key));
        if let Some(kind) = SwitchKind::ALL.into_iter().find(|k| k.table_key() == key) {
            *state.names_mut(kind) = read_names(r, &path, kind, v)?;
            continue;
        }
        match key.as_str() {
            "description" => state.description = Some(r.string(&path, v)?.to_owned()),
            "voltages" => {
                for (net, v) in r.table(&path, v)? {
                    let path = format!("{path}.{}", toml_key(net));
                    let volts = read_voltage(r, &path, v)?;
                    if volts.min == 0.0 && volts.max == 0.0 {
                        return Err(r.err(&path, "a rail at 0 V is off: list it in `off`"));
                    }
                    state.voltages.insert(net.clone(), volts);
                }
            }
            _ => r.unknown(&path),
        }
    }
    if let Some(net) = state.voltages.keys().find(|n| state.off.contains(*n)) {
        return Err(r.err(path, format!("{net} is off and has a voltage")));
    }
    Ok(state)
}

fn read_names(
    r: &Reader,
    path: &str,
    of: SwitchKind,
    v: &Value,
) -> Result<BTreeSet<String>, ProjectFileError> {
    let what = match of {
        SwitchKind::Board => "linked boards",
        SwitchKind::Source => "connectors and batteries",
        SwitchKind::Supply => "nets",
    };
    let names = v
        .as_array()
        .ok_or_else(|| r.err(path, format!("a list of {what}, not {}", kind(v))))?;
    let names = names
        .iter()
        .map(|name| Ok(r.string(path, name)?.to_owned()));
    names.collect()
}

/// The named states of the project file by the switches of a design, by name
pub fn named(config: &Config, switches: &Switchboard) -> Vec<Named> {
    let states = config.states.iter();
    states
        .map(|(name, def)| {
            let mut unknown = Vec::new();
            let mut changed = SwitchSet::new();
            for kind in SwitchKind::ALL {
                for item in def.names(kind) {
                    match switches.find(kind, item) {
                        Some(key) => {
                            changed.insert(key);
                        }
                        None => unknown.push(no_such(kind, item)),
                    }
                }
            }
            let volts = def.voltages.iter().filter_map(|(net, volts)| {
                let id = switches.net(net);
                if id.is_none() {
                    unknown.push(no_such(SwitchKind::Supply, net));
                }
                Some((id?, volts.span()))
            });
            let volts = volts.collect();
            let mut named = Named {
                name: name.clone(),
                changed,
                volts,
                unknown,
                contradictions: Vec::new(),
            };
            // Without a detached board the circuit at hand is the one the state is about
            if switches.gone(&named.changed).is_empty() {
                named.contradictions = switches.contradictions(&named, &def.off);
            }
            named
        })
        .collect()
}

fn no_such(kind: SwitchKind, name: &str) -> String {
    match kind {
        SwitchKind::Board => format!("no board {name} is linked"),
        SwitchKind::Source => format!("{name} is no connector or battery that brings power"),
        SwitchKind::Supply => format!("no board has a net {name}"),
    }
}

/// Where the project file has a named state: `states.sleep`
pub(crate) fn place(name: &str) -> String {
    format!("{TABLE}.{}", toml_key(name))
}

/// The named states by the switches of several boards that are not linked: a switch is changed where a board has it,
/// and unknown where none does. The voltages are those of the first board.
pub fn named_on_all<'a>(
    config: &Config,
    switches: impl IntoIterator<Item = Switchboard<'a>>,
) -> Vec<Named> {
    let mut each = switches.into_iter().map(|s| named(config, &s));
    let mut all = each.next().unwrap_or_default();
    for board in each {
        for (state, here) in all.iter_mut().zip(board) {
            state.changed.extend(here.changed);
            state.unknown.retain(|p| here.unknown.contains(p));
            for more in here.contradictions {
                if !state.contradictions.contains(&more) {
                    state.contradictions.push(more);
                }
            }
        }
    }
    all
}

/// The named states for the power analysis of a board. A state with other boards detached than those the analysis is
/// of (`detached`) is left out.
pub(crate) fn given(
    config: &Config,
    switches: &Switchboard,
    detached: &BTreeSet<String>,
) -> Vec<GivenState> {
    let states = named(config, switches).into_iter();
    states
        .filter(|state| switches.gone(&state.changed) == *detached)
        .map(|state| GivenState {
            causes: switches.causes(&state.changed),
            source: Provenance::ProjectFile {
                file: config.file.clone().unwrap_or_default(),
                key: place(&state.name),
            },
            name: state.name,
            volts: state.volts,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;
    use crate::states::SwitchKey;

    fn state(text: &str) -> StateDef {
        let config = ProjectFile::parse("t.berc.toml", text).unwrap().config;
        config.states["sleep"].clone()
    }

    fn error(text: &str) -> String {
        let read = ProjectFile::parse("t.berc.toml", text);
        read.unwrap_err().to_string()
    }

    #[test]
    fn a_table_reads_back_as_its_switches() {
        let def = state(
            "[states.sleep]\ndescription = \"stopped\"\ndetached = [\"display\"]\nabsent = [\"BT1\"]\noff = [\"+1V8\"]\n",
        );
        assert_eq!(def.description.as_deref(), Some("stopped"));
        let set = SwitchSet::from([
            SwitchKey::board("display"),
            SwitchKey::source("BT1"),
            SwitchKey::supply("+1V8"),
        ]);
        let written = StateDef::of(&set);
        assert_eq!(
            written,
            StateDef {
                description: None,
                ..def
            }
        );
    }

    #[test]
    fn the_names_of_the_states_of_every_project_are_refused() {
        for name in ["All on", "all on", "OFF"] {
            let e = error(&format!("[states.\"{name}\"]\noff = [\"+1V8\"]\n"));
            assert!(e.contains("take another name"), "{e}");
        }
    }

    #[test]
    fn a_table_of_the_old_form_says_how_to_write_it() {
        let e = error("[power_states.deep-sleep]\noff = [\"+1V8\"]\n");
        assert!(e.contains("write [states.deep-sleep]"), "{e}");
    }

    #[test]
    fn a_rail_at_zero_volts_belongs_into_off() {
        let e = error("[states.sleep]\nvoltages = { VBAT = 0 }\n");
        assert!(e.contains("list it in `off`"), "{e}");
        let low = state("[states.sleep]\nvoltages = { VBAT = { min = 0, max = 4.2 } }\n");
        assert_eq!(low.voltages.len(), 1);
    }

    #[test]
    fn a_rail_is_not_off_with_a_voltage() {
        let e = error("[states.sleep]\noff = [\"+1V8\"]\nvoltages = { \"+1V8\" = 1.8 }\n");
        assert!(e.contains("+1V8 is off and has a voltage"), "{e}");
    }
}
