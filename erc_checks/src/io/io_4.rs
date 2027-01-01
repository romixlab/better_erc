//! `IO-4` Fault under an assumed default state of an IO pin

use super::io_default::{Rests, faults};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Io4;

static META: CheckMeta = CheckMeta {
    id: "IO-4",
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
    overlaps: &["IO-5"],
    params: &[],
};

impl Check for Io4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Supplies and outputs that work against each other while every port is in its default state, where the state of a
    /// port is taken as high-Z because nothing states it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        faults(cx, &META, Rests::Assumed)
    }
}

inventory::submit!(Registered(&Io4));

#[cfg(test)]
mod tests {
    #[test]
    fn supplies_and_outputs_that_pulls_switch_on() {
        // The pulls of Q1 and Q2 turn both on: 5 V and 3.3 V meet on +VIO_A. The pull-downs of U3 and U4 turn both
        // buffers onto /BUS. Right: Q3 and Q4 (one is pulled off), Q5 and Q6 (a diode behind each), U5 and U6 (one is
        // pulled off), Q7 beside Q8 (the line of Q8 has no pull), Q11 and Q12 on U10, whose ports have a stated state (IO-5)
        let found = crate::testing::fingerprints(&super::Io4, "io-4_default_states");
        assert_eq!(
            found,
            [
                "IO-4:net +VIO_A|part Q1|part Q2",
                "IO-4:net /BUS|pin U3.4|pin U4.4",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn half_bridges_and_bus_switches() {
        // The pulls of Q1 and Q2 turn both on, and the pull-down of U2 closes it between the outputs of U3 and U4.
        // Right: Q3 and Q4 (both pulled off), Q5 and Q6 (one is pulled off), U5 (pulled open)
        let found =
            crate::testing::fingerprints(&super::Io4, "io-4_bridges_and_switches");
        assert_eq!(
            found,
            [
                "IO-4:net /FAR_A|net /NEAR_A|part U2",
                "IO-4:net /OUT_A|part Q1|part Q2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn buffers_in_parallel() {
        // U2 and U3 drive /DOUT together, both on by the pull-down of their one enable line
        let found = crate::testing::fingerprints(&super::Io4, "io-4_shared_enable");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn outputs_on_a_board_without_a_source() {
        // J1 is moved off its wires, so nothing brings +5V in: the supplies are not judged, the buffers are
        let sheet = include_str!("../../../test_schematics/sources/io-4_default_states.kicad_sch");
        let sheet = sheet.replace(
            "(at 30.48 35.56 0) (unit 1)",
            "(at 30.48 535.56 0) (unit 1)",
        );
        let found = crate::testing::fingerprints_of(&super::Io4, &sheet);
        assert_eq!(found, ["IO-4:net /BUS|pin U3.4|pin U4.4"], "{found:?}");
    }

    #[test]
    fn outputs_behind_a_chip_select() {
        // The input of each buffer is made a chip select. U10 has those of U3 and U4 low, so both are selected; with
        // the ports of U10 high neither drives
        let sheet = include_str!("../../../test_schematics/sources/io-4_default_states.kicad_sch");
        let sheet = sheet.replace(r#"(name "A" "#, r#"(name "~{CS}" "#);
        let supplies = "IO-4:net +VIO_A|part Q1|part Q2";
        let found = crate::testing::fingerprints_of(&super::Io4, &sheet);
        assert_eq!(
            found,
            [supplies, "IO-4:net /BUS|pin U3.4|pin U4.4"],
            "{found:?}"
        );
        let sheet = sheet.replace(
            r#""default_gpio_state" "low""#,
            r#""default_gpio_state" "high""#,
        );
        let found = crate::testing::fingerprints_of(&super::Io4, &sheet);
        assert_eq!(found, [supplies], "{found:?}");
    }
}
