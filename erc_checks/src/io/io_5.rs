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
    // Only supplies need the power states, and without a source none of them counts as on: outputs are judged anyway
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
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

    #[test]
    fn outputs_on_a_board_without_a_source() {
        // J1 is moved off its wires, so nothing brings +5V in, and the ports of U1 are stated as high-Z
        let sheet =
            include_str!("../../../test_schematics/sources/io-4_default_states.kicad_sch");
        let sheet = sheet
            .replace("(at 30.48 35.56 0) (unit 1)", "(at 30.48 535.56 0) (unit 1)")
            .replace(
                r#"(property "Reference" "U1" "#,
                r#"(property "default_gpio_state" "high_z" (at 0 0 0)) (property "Reference" "U1" "#,
            );
        let found = crate::testing::fingerprints_of(&super::Io5, &sheet);
        assert_eq!(found, ["IO-5:net /BUS|pin U3.4|pin U4.4"], "{found:?}");
    }
}
