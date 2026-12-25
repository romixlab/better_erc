//! What a pin can do, what it takes, and what it sees.

use super::logic::LogicLevels;
use super::net::LineLevel;
use crate::workspace::ItemRef;
use crate::workspace::query::states::NetInState;
use crate::workspace::query::{Named, Selection};
use erc_analysis::pins::Pin;
use erc_model::part_data::{McuPin, ResetRole};
use erc_model::{PartClass, Subject};

/// What is known of a pin beside its row in the part
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PinFacts {
    /// What the part data, the class and the name say of it; `None` for a part that is not fitted
    pub model: Option<Pin>,
    /// The supply its levels refer to
    pub supply: Option<PinSupply>,
    /// The GPIO and its alternate functions, for a pin of an MCU that berc has the vendor's data of
    pub mcu: Option<McuPin>,
    /// Whether the part is an MCU: one without [`PinFacts::mcu`] is then not in the vendor's data
    pub is_of_mcu: bool,
    /// What it does from reset on
    pub at_reset: Vec<ResetRole>,
    /// The levels of its logic family, or why they are not known; `None` for a part of no logic family
    pub logic: Option<Result<LogicLevels, String>>,
    /// Its net in each state of the project; empty for a signal
    pub states: Vec<NetInState>,
    /// The high levels it gives and gets
    pub levels: Vec<LineLevel>,
}

/// The supply that a pin's levels refer to
#[derive(Clone, Debug, PartialEq)]
pub struct PinSupply {
    pub net: Named,
    /// `None` when nothing states its voltage
    pub volts: Option<f64>,
}

impl Selection {
    /// What is known of the pin `item` names; `None` when that is no pin on a selected board
    pub fn pin_facts(&self, item: &ItemRef) -> Option<PinFacts> {
        let (selected, Subject::Pin(board, own)) = self.find(item)? else {
            return None;
        };
        let on = selected.circuit(board)?;
        let id = on.circuit.pin(board, own)?;
        let analyses = &on.circuit.analyses;
        let pin = on.circuit.on().pin(id);
        let model = analyses.pins.get(id).cloned();
        let of_model = model.as_ref().and_then(|m| Some(m.supply.as_ref()?.value));
        let supply = of_model.or_else(|| Some(analyses.electrical.supplies.get(&id)?.net));
        let levels = match pin.net {
            Some(net) => on.line_levels(net),
            None => Vec::new(),
        };
        let states = pin
            .net
            .map(|net| selected.supplied_states(on.circuit.members(net)));
        let is_own = |level: &LineLevel| {
            level.driver.as_ref().is_some_and(|d| d.item == *item) || level.receiver.item == *item
        };
        Some(PinFacts {
            supply: supply.map(|net| PinSupply {
                net: on.net(net),
                volts: on.voltage(net).map(|(span, _)| span.nominal),
            }),
            mcu: analyses.mcu.pins.get(&id).cloned(),
            is_of_mcu: matches!(analyses.classes.get(pin.part), PartClass::Mcu),
            at_reset: analyses.mcu.at_reset(id).to_vec(),
            logic: on.logic_levels(pin.part, supply),
            states: states.unwrap_or_default(),
            levels: levels.into_iter().filter(is_own).collect(),
            model,
        })
    }
}
