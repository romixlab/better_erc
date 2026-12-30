//! The parts without a supply until the firmware of an MCU turns it on, for `BOOT-6` and `LOGIC-5`

use crate::Ctx;
use crate::io::io_levels::reset_level;
use crate::text::{designators, pin_list};
use erc_analysis::power_states::{Cause, Control, Feed};
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The supplies of a part that its MCU's firmware has to turn on
#[derive(Clone)]
pub(crate) struct Unsupplied {
    /// The pins of the MCU that turn them on
    drivers: BTreeSet<PinId>,
    /// The enables, gates and bases they drive
    enables: BTreeSet<PinId>,
    /// The switches and regulators that are off
    pub parts: BTreeSet<PartId>,
}

impl Unsupplied {
    /// `has no supply until U1.29 (PA8) turns on U9`
    pub(crate) fn text(&self, cx: &Ctx) -> String {
        let drivers: Vec<PinId> = self.drivers.iter().copied().collect();
        format!(
            "has no supply until {} {} on {}",
            pin_list(cx, &drivers),
            if drivers.len() == 1 { "turns" } else { "turn" },
            designators(cx, self.parts.iter().copied())
        )
    }

    pub(crate) fn pins(&self) -> Vec<PinId> {
        self.drivers.union(&self.enables).copied().collect()
    }
}

/// The parts with every supply off while the pins of `mcu` are as its reset leaves them, though they have one with
/// everything on. Only what a pull holds off counts: without one, the level of the enable is not known.
pub(crate) fn unsupplied(cx: &Ctx, mcu: PartId) -> BTreeMap<PartId, Unsupplied> {
    let states = cx.power_states();
    let mut out = BTreeMap::new();
    // Without a source, no supply is known to come up at all
    let Some(resting) = states.resting().filter(|_| !states.sources.is_empty()) else {
        return out;
    };
    let (tree, board) = (cx.power_tree(), cx.board());
    let without = states.unpowered(resting, tree, board);
    let drivers = states.switched.iter().map(|s| s.driver);
    for driver in drivers.filter(|driver| board.pin(*driver).part == mcu) {
        let switched = || {
            states
                .feeds
                .iter()
                .filter(move |f| f.is_switched_by(driver))
        };
        if !switched().all(|feed| is_held_off(cx, feed, mcu)) {
            continue;
        }
        let causes = BTreeSet::from([Cause::SwitchedOff(driver)]);
        let (volts, graph) = (BTreeMap::new(), crate::conn::circuit_protect::graph(cx));
        let state = states.state(String::new(), causes, &volts, tree, graph);
        let off = states.unpowered(&state, tree, board);
        // What starts the MCU again and again is `LOGIC-5`'s
        if off.contains(&mcu) {
            continue;
        }
        for part in off.difference(&without) {
            let entry = out.entry(*part).or_insert_with(|| Unsupplied {
                drivers: BTreeSet::new(),
                enables: BTreeSet::new(),
                parts: BTreeSet::new(),
            });
            entry.drivers.insert(driver);
            entry.enables.extend(switched().filter_map(|f| f.enable));
            entry.parts.extend(switched().map(|f| f.part));
        }
    }
    out
}

/// Whether pulls hold a feed off while no firmware of `mcu` runs, and only pins of `mcu` can turn it on. That a port
/// drives the line at all is an assumption, and holds for this question: until the firmware runs it does not.
fn is_held_off(cx: &Ctx, feed: &Feed, mcu: PartId) -> bool {
    let Control::Driven {
        driver,
        high,
        others,
        idle,
    } = &feed.control.value
    else {
        return false;
    };
    let mut drivers = vec![*driver];
    drivers.extend(others.iter().copied());
    feed.terms.is_none()
        && idle.as_deref() == Some(&Control::Never)
        && drivers.iter().all(|p| cx.board().pin(*p).part == mcu)
        && reset_level(cx, &drivers).is_none_or(|level| level.value != *high)
}
