# `IO-3` Enable driven by an MCU or SoC GPIO without a pull

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-9 |

<!-- berc:facts-end -->

**Looks at.** Enable pin roles, GPIO default states, `default_gpio_state`.

**What it catches.** The special case of `IO-2` that hurts: an enable, power-switch control, reset or chip select of another part driven by a GPIO with no pull, unless the GPIO's reset state is declared with the `default_gpio_state` part property.

**Why it matters.** Enables decide whether rails, outputs and motors are on. Undefined during boot means a rail may come up when it should not, a load switch connects VBUS to a port before the firmware has negotiated anything, or a regulator glitches on every reset. Reboots happen more often than power-ups: watchdog, debugger reset, firmware update.

**Example.** B153A drives every select and enable from the MCU and gives each one a pull-down, on purpose, so that a reset or a halted MCU means VBUS to the device under test off, the level shifter off and the header VBUS off (B153A hardware reference §14). B200A rev A missed one: `EXP.~OE` of its shift registers (`IO-12`).

**How to check.** For each pin with an enable or chip-select role (`NET-7`) driven by an MCU GPIO (`NET-9`), require a resistor to a rail on the net, or a `default_gpio_state` on the driving pin that the project vouches for.

**Fix.** A pull to the safe state: off for power, deselected for chip selects, held in reset only where that is the intent (`IO-13`).

**References.** SCBA004E §5; RP2350 §9.3 (GPIOs pulled low at reset); AN4899 §6.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
