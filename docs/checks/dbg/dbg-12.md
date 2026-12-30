# `DBG-12` No 0R series resistor where one would help debugging

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist (candidates only |

<!-- berc:facts-end -->

**Looks at.** The channels of level translators and the strap pins of ICs, with the resistor and jumper footprints on their nets, fitted or not.

**What it catches.** Places where a 0 Ω footprint would make a later fix cheap, beyond the fixed rules of `DBG-9`, `DBG-10` and `DBG-11`: a signal that may need inverting, a strap that may need the other level, a level shifter that may need bypassing.

**Why it matters.** The cheapest rework is fitting or removing a part that is already on the board. Which nets are uncertain is a judgement on the design's risk, not a rule: a new part, an unclear datasheet, a protocol the team has not used.

**Example.** A board has unpopulated 0 Ω footprints that bypass its TXS0102 level shifter. When the shifter turns out to be weak for push-pull signals, the bypass is the obvious fallback.

**How to check.** better_erc lists candidates for a reviewer or an LLM to rank; the decision stays with a person. All places of a board are one candidate that names the parts. There are two kinds:

- a channel in use of a translator that finds the direction by itself or is a pass gate, with no resistor or jumper footprint from one side to the other. A translator with a direction pin and a buffer are left out.
- a strap pin that is tied straight to a rail or ground, with no resistor between. A strap with a pull is left out, because that resistor can move.

A signal that may need inverting, and a net to a part that is new to the team, are not in a schematic.

**Fix.** Add the footprints the reviewer picks, DNP by default where the straight path is the expected one.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
