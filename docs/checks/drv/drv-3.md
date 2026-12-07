# `DRV-3` PWM from MCU or SoC pins driving transistors directly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Pin functions (PWM), the FET's gate charge.

**What it catches.** A timer or PWM output of an MCU or SoC wired to the gate of a power MOSFET (or base of a power transistor) with no driver in between; the suggestion is a gate driver.

**Why it matters.** A GPIO sources and sinks a few milliamps to a few tens of milliamps; a power FET's gate charge is tens of nanocoulombs. The edges become microseconds long, the FET spends that time in its linear region at every switching event and heats, and the drain's dV/dt couples back into the pin through the Miller capacitance. A fault in the FET (gate-drain short) puts the load voltage on the MCU pin.

**Example.** A 20 kHz PWM from a timer pin into an IRLZ44N driving a 12 V heater: the FET runs hot at half load, the switching losses rather than RDS(on) dominate; a gate driver (UCC27517 class) fixes it.

**How to check.** Pins with a PWM function (`NET-12`) whose net reaches a transistor's gate or base through at most a resistor; flag with the FET's gate charge where known.

**Fix.** A gate driver, or a series resistor plus a gate-source pull-down for slow PWM; keep the pin off the gate directly.

**References.** SLUA618 §3.1 "PWM Direct Drive", §3.1.2 "Driver Protection", §2.3 "MOSFET Critical Parameters" (Miller effect); AN11158 §2.6.2.1 "Gate charge".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
