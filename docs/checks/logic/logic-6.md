# `LOGIC-6` Current through one pin above its maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Per-pin current limits, load currents.

**What it catches.** A logic output whose load draws more than the pin's absolute maximum: an LED with no resistor, a relay or solenoid coil, a buzzer, a low-value pull, a heavy chain of inputs and pulls.

**Why it matters.** Beyond the rated current the output's VOH/VOL is meaningless, the pin's FETs heat and degrade, and an inductive load's turn-off spike goes straight into the pin's clamp. The part does not fail at once, which is why it ships.

**Example.** A 5 V relay coil (70 Ω, 70 mA) straight on a 3.3 V MCU pin rated 15 mA (STM32G0B1 Table 22): the relay clicks weakly on the bench, the pin dies within weeks, and the coil's kickback has no diode.

**How to check.** For each output, the load current from the parts on its net (LED with its series resistor and Vf, coil resistance from part data, pulls to the opposite rail; `NET-7`) against the pin's IOH/IOL maximum.

**Fix.** A series resistor, a transistor or MOSFET driver (with a flyback diode for coils), or a driver IC.

**References.** STM32G0B1 Table 22; AN4899 §5.1.4; AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
