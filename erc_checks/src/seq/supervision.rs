//! What `SEQ-11`, `SEQ-12` and `BAT-8` share: the voltage supervisors and watchdogs of a board, with the pins that tell of a
//! fault and the pin that firmware kicks.

use crate::Ctx;
use erc_analysis::pin_name::{PinFunction, states};
use erc_analysis::pins::named_pins;
use erc_model::{EcadPinType, PartId, PinId};

/// The symbol library whose parts are supervisors also without part data
const LIBRARY: &str = "Power_Supervisor:";

/// A supervisor or watchdog, by its part data or its symbol
pub(crate) struct Guard {
    pub part: PartId,
    /// The reset and watchdog outputs
    pub outputs: Vec<PinId>,
    pub watchdog: Option<Watchdog>,
}

/// The pin that firmware has to toggle in time
pub(crate) struct Watchdog {
    pub pin: PinId,
    /// The datasheet says that an open pin turns the watchdog off
    pub is_off_open: bool,
}

impl Guard {
    /// `None` for a part that is no supervisor, or whose symbol has no reset or watchdog output
    pub fn of(cx: &Ctx, part: PartId) -> Option<Guard> {
        let guard = Guard::from_data(cx, part).or_else(|| Guard::from_symbol(cx, part))?;
        (!guard.outputs.is_empty()).then_some(guard)
    }

    fn from_data(cx: &Ctx, part: PartId) -> Option<Guard> {
        let data = cx.part_data().get(part)?.data.supervisor.as_ref()?;
        let named = |name: &String| named_pins(cx.view(), part, std::slice::from_ref(name));
        let kick = data.watchdog_input.as_ref().map(named).unwrap_or_default();
        Some(Guard {
            part,
            outputs: data.outputs.iter().flat_map(named).collect(),
            watchdog: kick.first().map(|pin| Watchdog {
                pin: *pin,
                is_off_open: data.watchdog_off_open,
            }),
        })
    }

    fn from_symbol(cx: &Ctx, part: PartId) -> Option<Guard> {
        let inst = cx.board().part(part);
        if !inst.lib_id.starts_with(LIBRARY) || cx.classes().get(part).is_programmable() {
            return None;
        }
        let mut kicks = inst.pins.iter().copied().filter(|p| word(cx, *p) == "WDI");
        let (kick, None) = (kicks.next(), kicks.next()) else {
            return None;
        };
        Some(Guard {
            part,
            outputs: inst
                .pins
                .iter()
                .copied()
                .filter(|p| tells(cx, *p))
                .collect(),
            watchdog: kick.map(|pin| Watchdog {
                pin,
                is_off_open: false,
            }),
        })
    }
}

/// Whether a pin is a reset or watchdog output by its name and type
fn tells(cx: &Ctx, pin: PinId) -> bool {
    let inst = cx.board().pin(pin);
    let is_output = matches!(
        inst.etype.get(),
        Some(
            EcadPinType::Output
                | EcadPinType::OpenCollector
                | EcadPinType::OpenEmitter
                | EcadPinType::TriState
        )
    );
    is_output && (states(inst.function_text(), PinFunction::Reset) || word(cx, pin) == "WDO")
}

/// A pin's name in upper case without its active-low marks
pub(super) fn word(cx: &Ctx, pin: PinId) -> String {
    let name = cx.board().pin(pin).name.to_uppercase();
    name.replace("~{", "").replace(['}', '#'], "")
}
