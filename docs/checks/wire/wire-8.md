# `WIRE-8` Unconnected pin without a no-connect flag

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic (no-connect flags), pin types.

**What it catches.** A pin connected to nothing that carries no no-connect flag.

**Why it matters.** The flag is the designer's signature: "I read this pin and decided". An open pin without it is undecided, and a review cannot tell an intended spare from a forgotten input. Forgotten inputs float (`IO-1`), forgotten supply and ground pins leave a part half-powered.

**Example.** A second VDD pin of an MCU in LQFP48 hidden on another unit of the symbol and never placed: the pin is open, there is no flag, and the core runs from one supply pin until it brown-outs under load.

**How to check.** Pins on one-pin nets without a flag at their end in the schematic. The netlist alone sees the pin as unconnected but cannot tell whether a flag was placed, so this reads the schematic.

**Fix.** Connect the pin, or flag it after checking the datasheet for `WIRE-9`.

**References.** KiCad "Pin not connected" (`pin_not_connected`), section "No-connection flags"; catalogue `IO-1`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
