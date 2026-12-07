# `DRV-18` LED forward voltage above its rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** LED forward voltage (colour or part data), the supply.

**What it catches.** An LED (or several in series) whose total forward voltage is at or above the voltage driving it, so it never lights, or lights only faintly on the best part.

**Why it matters.** Forward voltage depends on the colour: red about 1.8-2.2 V, green 2-3.3 V, blue and white 2.8-3.6 V. A white LED on 1.8 V does not light at all; on 3.3 V with a GPIO and a resistor it lights dimly and varies part to part; two reds in series on 3.3 V barely glow.

**Example.** A white indicator LED on a 1.8 V IO rail of an FPGA bank: it never lights, and nobody notices until assembly.

**How to check.** For each LED chain, the Vf from the part data (or the colour in the value) times the number in series, against the rail or the driving pin's VOH.

**Fix.** Power the LED from a higher rail and switch it with a transistor, choose a lower-Vf colour, or use a driver with a boost.

**References.** Wikipedia, LED circuit "Power source considerations"; the LED datasheet (VF at the operating current).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
