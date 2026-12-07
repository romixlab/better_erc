# `LVL-12` Level shifter direction pin (DIR) floating, or fixed against the signal's direction

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** DIR pin role, signal direction.

**What it catches.** A direction-controlled translator (LVC1T45, LVC2T45, 74LVC245) whose DIR input is unconnected, driven by something that is undefined at reset, or tied to the level that points the channel against the actual signal.

**Why it matters.** A floating DIR is a floating CMOS input: random direction, possibly oscillating, and two outputs fighting on the side that should have been an input. A DIR tied the wrong way turns the translator's output against the real driver: both drive the line, one of them at the wrong voltage.

**Example.** B200A's IO channels use one SN74LVC1T45 each with DIR pulled down by 10 kΩ, so every channel starts as an input (the safe state). On rev A, DIR of IO0-IO3 come from the 595 chain, whose outputs are undefined while `EXP.~OE` floats low at power-up (`IO-12`): until the firmware loads the chain, those four channels may drive the user's connector.

**How to check.** DIR pins (`NET-7`) must have a driver that is defined at reset or a pull; for a tied DIR, compare the selected direction with the functions of the pins on both sides (`NET-12`).

**Fix.** A pull on DIR to the "input" direction (B → A towards the controller), driven by a pin that is valid at reset; tie DIR only when the direction never changes.

**References.** SN74LVC2T45 (DIR referenced to VCCA, §8.1 "no floating I/Os when changing direction"); SCEA035A §2; B200A hardware reference §4 and §6.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
