# `WIRE-9` No-connect flag on a pin that must be tied

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Pin data ("must connect" pins, exposed pads), no-connect flags.

**What it catches.** A no-connect flag on a pin that the datasheet requires to be connected: an unused CMOS input, a mode or test pin that must be tied to GND, a second supply pin, an exposed pad that is the ground connection.

**Why it matters.** The flag makes ERC quiet, so the open pin passes every automated check. An unused logic input floats and draws shoot-through current or oscillates; a TEST pin left open may enter a factory mode; an exposed pad that carries ground (many QFN regulators and RF parts) leaves the part with no ground or no heat path.

**Example.** A 74LVC2G08 using one gate, the other gate's inputs flagged no-connect: they float, the unused gate toggles with noise and adds milliamps of supply current. A DRV8833 with its exposed pad flagged: it is the ground and thermal pad, the part overheats at a fraction of its rating.

**How to check.** Pins flagged no-connect whose pin data says "must connect" (unused inputs of logic, supply and ground pins, EP of parts where the datasheet requires it); the pin data comes from the library or `NET-7`.

**Fix.** Tie unused inputs to GND or VCC (the datasheet's recommendation), tie mode pins as specified, solder the pad to ground.

**References.** SDYA009 §3 "Unused Inputs"; SCBA004 §1 (floating CMOS inputs), §5 (pull-up or pull-down resistors); the device datasheets (pin descriptions, "thermal pad" notes).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
