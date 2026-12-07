# `PAS-27` Resistor array whose elements sit at very different potentials or mix power and precision

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-23, NET-24 |

<!-- berc:facts-end -->

**Looks at.** The nets on each element of the array, their voltages and roles.

**What it catches.** A resistor array or network whose elements connect to nets at voltages that differ by more than the array's element-to-element rating, or that mixes elements dissipating real power with elements in a precision role.

**Why it matters.** Elements of an array share one substrate with sub-millimetre spacing: the insulation between them is rated (Vishay ACAS: 100 V), and the thermal coupling is deliberately strong. A 48 V pull-up next to a 3.3 V signal can exceed the rating; a hot element shifts its precision neighbour. The same coupling is what makes matched networks track well in a ratio.

**Example.** A four-element array used for two 3.3 V pull-ups and a 60 V divider's top resistor.

**How to check.** For parts classed as arrays, take the nets of each element's two pins, report a voltage difference between adjacent elements above the array's isolation rating (default 50 V as an estimate), and elements in roles with dissipation above a fraction of the rating next to precision roles.

**Fix.** Separate resistors for the high-voltage or power element; keep arrays for like signals and for matched ratios.

**References.** V-ACAS; V-ARRAYAN.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
