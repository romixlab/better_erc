//! The levels, the drive, the pull and the reset state of a pin in words.

use super::parts::volts_words;
use better_erc::analysis::pins::Drive;
use better_erc::analysis::value::format_si;
use better_erc::model::Unit;
use better_erc::model::part_data::{InnerPull, Level, PullSide, ResetState};

pub(super) fn drive(drive: Drive) -> &'static str {
    match drive {
        Drive::Input => "never, an input",
        Drive::PushPull => "both ways, push-pull",
        Drive::OpenDrain => "low only, open drain",
        Drive::OpenSource => "high only, open source",
        Drive::Tristate => "both ways or not at all, tri-state",
        Drive::Bidirectional => "as input or output",
    }
}

/// A level in volts, with the share of the supply it is; the share alone where the supply is not known
pub(super) fn level(level: Level, supply: Option<f64>) -> String {
    let rule = match level {
        Level::Volts(volts) => return volts_words(volts),
        Level::OfSupply(share) => {
            let share = (share * 1000.0).round() / 1000.0;
            format!("{share} x supply")
        }
        Level::AboveSupply(above) if above < 0.0 => {
            format!("supply - {}", volts_words(-above))
        }
        Level::AboveSupply(above) => format!("supply + {}", volts_words(above)),
    };
    match level.volts(supply) {
        Some(volts) => format!("{} ({rule})", volts_words(volts)),
        None => rule,
    }
}

pub(super) fn pull(pull: &InnerPull) -> String {
    let side = match pull.side {
        PullSide::Up => "up",
        PullSide::Down => "down",
    };
    let ohms = |ohms: f64| format_si(ohms, Unit::Ohm);
    let figure = pull.ohms.as_ref();
    let size = figure.and_then(|r| match (r.min, r.typ, r.max) {
        (_, Some(typ), _) => Some(ohms(typ)),
        (Some(min), None, Some(max)) if min != max => {
            Some(format!("{} to {}", ohms(min), ohms(max)))
        }
        (Some(one), None, _) | (None, None, Some(one)) => Some(ohms(one)),
        (None, None, None) => None,
    });
    size.map_or_else(|| side.to_owned(), |size| format!("{side}, {size}"))
}

pub(super) fn reset(state: ResetState) -> &'static str {
    match state {
        ResetState::HighZ => "high impedance",
        ResetState::Low => "low",
        ResetState::High => "high",
        ResetState::PullUp => "pulled up",
        ResetState::PullDown => "pulled down",
        ResetState::Analog => "analog",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_says_the_volts_and_the_rule() {
        let share = Level::OfSupply(0.7);
        assert_eq!(level(share, Some(3.3)), "2.31 V (0.7 x supply)");
        assert_eq!(level(share, None), "0.7 x supply");
        let above = Level::AboveSupply(0.3);
        assert_eq!(level(above, Some(3.3)), "3.6 V (supply + 0.3 V)");
        assert_eq!(level(Level::Volts(5.5), None), "5.5 V");
    }
}
