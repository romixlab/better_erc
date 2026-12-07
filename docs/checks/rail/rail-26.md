# `RAIL-26` Asynchronous converter rectifying through a slow diode or a body diode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-6, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Switching node, the rectifier part and its type.

**What it catches.** A non-synchronous buck or boost whose rectifier is a standard silicon diode (1N4148, 1N400x, S1x) or relies on a MOSFET body diode instead of a Schottky.

**Why it matters.** The rectifier carries the full inductor current every cycle. A silicon diode's 0.7-1 V forward drop costs efficiency, and its reverse recovery at hundreds of kHz turns into current spikes, heat and EMI on the switch node. A 1N400x has microseconds of recovery: at 500 kHz it barely blocks at all.

**Example.** A 12 V to 5 V asynchronous buck at 500 kHz built with an S1M (1 A, 1000 V standard recovery) instead of an SS34: hot diode, ringing switch node, efficiency down by 10 points.

**How to check.** Find the diode on the switch node (`NET-6`), decode its type from the MPN or part class (Schottky, ultrafast, standard), report a non-Schottky in a low-voltage converter.

**Fix.** A Schottky with forward current above the output current and a voltage rating above Vin (boost: Vout); or a synchronous part.

**References.** SLVA477 §4 (rectifier diode selection: use Schottky diodes); SLVA372 §4; AoE3 chapter 9.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
