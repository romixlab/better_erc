//! `IO-5` Fault under the known default state of an IO pin

use super::io_default::{Rests, faults};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Io5;

static META: CheckMeta = CheckMeta {
    id: "IO-5",
    category: "IO",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Io5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Supplies and outputs that work against each other while every port is in its default state, where the part property
    /// `default_gpio_state` or the part data states that of each port
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        faults(cx, &META, Rests::Known)
    }
}

inventory::submit!(Registered(&Io5));

#[cfg(test)]
mod tests {
    #[test]
    fn stated_ports_that_switch_two_supplies_on() {
        // The property of U10 has its ports low after reset: Q11 and Q12 are on. Right: all that hangs on U1, whose
        // ports nothing states (IO-4)
        let found = crate::testing::fingerprints(&super::Io5, "io-4_default_states");
        assert_eq!(found, ["IO-5:net +VIO_E|part Q11|part Q12"], "{found:?}");
    }
}
