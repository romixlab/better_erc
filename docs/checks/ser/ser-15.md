# `SER-15` CAN transceiver STB, S or EN pin floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-9 |

<!-- berc:facts-end -->

**Looks at.** Transceiver mode pins, pulls, MCU pin reset state.

**What it catches.** A CAN transceiver's mode pin (STB, S, EN, RS, SILENT) left unconnected, or driven by an MCU pin with no pull, so its mode at power-up and during reset is set by an internal bias or by nothing.

**Why it matters.** Internal pulls choose the safe mode, which is usually not the working one: the TCAN1042 pulls STB up into standby, where the driver is off and only the wake-up receiver runs. A floating mode pin with no internal pull (the SN65HVD230's RS pin selects high speed, slope control or listen-only by its level) sits at whatever leakage decides. The node receives nothing or transmits nothing, and the symptom looks like wrong bit timing.

**Example.** A TCAN1042 with STB left open on the schematic because "the reference design has it grounded": the transceiver stays in standby, RXD shows only the wake pattern filter, the MCU never sees a frame.

**How to check.** Mode pins of CAN transceivers (`NET-7`) that are unconnected, or on a net with only an MCU pin that floats in reset (`NET-9`) and no resistor.

**Fix.** Tie the mode pin to the working level (STB to GND, RS to GND for high speed) or drive it from a GPIO with a pull to the level wanted during reset.

**References.** TCAN1042H §9.3.5 (Floating Terminals), §9.4.3 (Standby Mode); SN65HVD230 §10.4 (Device Functional Modes).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
