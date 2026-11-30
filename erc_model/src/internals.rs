//! What sits behind a part's pins (CFG-11): the role of each pin of a connector (what the mated thing does on it:
//! a fan's tach is an open-collector output, its PWM an input) or of a module on headers (a dev board's 3V3 pins
//! are its onboard regulator's output), and which pins are joined inside a module on its own copper.
//!
//! The model only holds the result; erc_checks fills it from the `Internals` field of a part, a built-in or
//! project-file internals and the project file's own pin roles, each a [`crate::Fact`] with its source.

use crate::design::PinId;
use crate::fact::{Facts, Provenance};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the thing behind a pin does on it, as a pin type on that thing's own symbol would say
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RoleKind {
    /// A ground or return
    Ground,
    /// Takes power (a fan's +12 V)
    SupplyIn,
    /// Gives power it does not regulate itself (a battery's +, a cable's VBUS from a host)
    SupplyOut,
    /// Power whose direction the pinout does not fix (VBUS on a receptacle, a Pmod's VCC)
    Supply,
    /// The output of a regulator on the thing itself (a module's 3V3 pins)
    RegulatorOut,
    Input,
    Output,
    /// Open collector or open drain output
    OpenCollector,
    Bidirectional,
    Passive,
    /// A shield or shell contact
    Shield,
    /// Not connected on the thing
    NotConnected,
}

impl RoleKind {
    /// Every kind with its name in the internals files
    pub const NAMES: [(RoleKind, &'static str); 12] = [
        (RoleKind::Ground, "ground"),
        (RoleKind::SupplyIn, "supply_in"),
        (RoleKind::SupplyOut, "supply_out"),
        (RoleKind::Supply, "supply"),
        (RoleKind::RegulatorOut, "regulator_out"),
        (RoleKind::Input, "input"),
        (RoleKind::Output, "output"),
        (RoleKind::OpenCollector, "open_collector"),
        (RoleKind::Bidirectional, "bidirectional"),
        (RoleKind::Passive, "passive"),
        (RoleKind::Shield, "shield"),
        (RoleKind::NotConnected, "nc"),
    ];

    /// The name in the internals files (`open_collector`)
    pub fn name(self) -> &'static str {
        RoleKind::NAMES
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("", |(_, n)| n)
    }

    /// The kind of a name in the internals files
    pub fn from_name(name: &str) -> Option<RoleKind> {
        RoleKind::NAMES
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(k, _)| *k)
    }

    /// A power pin: ground or any supply
    pub fn is_power(self) -> bool {
        matches!(
            self,
            RoleKind::Ground
                | RoleKind::SupplyIn
                | RoleKind::SupplyOut
                | RoleKind::Supply
                | RoleKind::RegulatorOut
        )
    }
}

/// A resistor on the thing itself pulling the pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pull {
    Up,
    Down,
}

/// The role of one pin
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinRole {
    pub kind: RoleKind,
    /// The pinout's name for the pin (`TACH`, `3V3`)
    pub signal: String,
    /// The nominal voltage of a power pin, volts
    pub volts: Option<f64>,
    /// The pin carries the current of a motor or coil on the thing (a fan's power pins)
    pub inductive: bool,
    pub pull: Option<Pull>,
}

/// Pins joined inside a module on its own copper (one instance's `3V3` pins), never by name across modules
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Join {
    /// The module instance and its net (`bluepill@A 3V3`)
    pub name: String,
    pub pins: Vec<PinId>,
    pub source: Provenance,
}

/// The internals of a board's parts
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Internals {
    /// The role of each pin the internals describe
    pub roles: BTreeMap<PinId, Facts<PinRole>>,
    pub joins: Vec<Join>,
}

impl Internals {
    pub fn is_empty(&self) -> bool {
        self.roles.is_empty() && self.joins.is_empty()
    }

    /// The resolved role of a pin
    pub fn role(&self, pin: PinId) -> Option<&PinRole> {
        self.roles.get(&pin).and_then(Facts::get)
    }
}
