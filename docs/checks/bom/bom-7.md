# `BOM-7` Spare or debug part still fitted for release

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist (candidates: debug headers, bypass 0 Ω, test LEDs |

<!-- berc:facts-end -->

**Looks at.** The connectors on the debug pins of an MCU, the LEDs on its port pins, and which builds place them.

**What it catches.** Parts that only serve bring-up (debug headers, bypass 0 Ω links, test LEDs, jumper options) still mounted in the production variant.

**Why it matters.** Each one costs a placement and some are a risk in the field: a debug header invites a probe into a running product, a bypass link defeats the protection it bypasses, a debug LED drains a battery. Others must stay (the SWD pads for production programming). Which is which is a decision.

**Example.** A 0 Ω bypass across a level shifter is DNP in every variant and must stay so: fitted together with the shifter enabled, the MCU and the target drive each other at different levels. A BOM export that ignores the variant shows it as placed (`BOM-13`).

**How to check.** better_erc lists two kinds of candidates, one finding for each kind, and a person confirms:

- connectors that carry the data and the clock line of an SWD or JTAG port; Tag-Connect pads are left out, because no part is placed on them
- LEDs that a port pin of an MCU drives, straight or through a series resistor

A part that at least one variant leaves out has been decided on and is not listed. A 0 Ω link fitted across a part is [`SHORT-3`](../short/short-3.md). Test case `bom-7_bring_up_parts`.

**Fix.** A production variant with the debug parts DNP, reviewed once per release.

**References.** KiCad variants.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
