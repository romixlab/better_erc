# `RAIL-10` Switching regulator bootstrap capacitor missing or off value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** BST pin role, capacitor between BST and SW.

**What it catches.** A buck with a BST / BOOT pin and no capacitor from it to SW, a capacitor to ground instead of to SW, or a value far from the datasheet's.

**Why it matters.** The high-side N-MOSFET needs a gate voltage above Vin; the bootstrap capacitor, refreshed while SW is low, provides it. Without it the high side never turns fully on: no output, or a hot regulator in linear mode. To ground it is simply wrong; far too small and it sags during long on-times.

**Example.** The AP64060 on B153A: 100 nF from BST (pin 1) to SW (pin 6), as the datasheet asks. A copy of the symbol with BST to GND would give a buck that never starts.

**How to check.** For each BST pin (`NET-7` pin role), find a capacitor whose other pin is the part's SW net; compare its value with the part data.

**Fix.** A ceramic of the datasheet value (typically 100 nF) between BST and SW, close to the pins.

**References.** AP64060 pin description (BST) and "Bootstrap Capacitor and Low-Dropout (LDO) Operation".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
