# `PAS-26` Wirewound resistor where its inductance matters

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24 |

<!-- berc:facts-end -->

**Looks at.** The resistor's role (fast or high-frequency path), its technology and winding.

**What it catches.** Wirewound resistors (not of a non-inductive, Ayrton-Perry winding) as gate resistors, in snubbers, as fast current-sense or pulse resistors, or in RF and high-speed paths.

**Why it matters.** A wirewound resistor is a coil: its inductance rings with the circuit's capacitance, slows edges and overshoots a snubber it was meant to damp. Non-inductive windings cancel most of it (at the cost of half the maximum resistance value, Vishay NS and GN types); film and metal-strip parts have nanohenries.

**Example.** A 10 Ω 2 W wirewound in an RC snubber across a MOSFET: the snubber rings instead of damping.

**How to check.** For resistors in roles `GateResistor`, `Snubber`, `Shunt` with a fast signal, or on nets of a high-speed class, report wirewound technology without the non-inductive flag.

**Fix.** A non-inductive wirewound, a metal-film or thick-film pulse-rated part, or a metal-strip shunt.

**References.** V-RSNS; V-GGN; V-PULSE12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
