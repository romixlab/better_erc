# `RATE-27` Resistor pulse energy above its pulse rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-23, CFG-5, CFG-7, RPT-26 |

<!-- berc:facts-end -->

**Looks at.** The pulse the resistor takes (energy and duration: inrush, a capacitor discharge, a gate drive, a surge), its pulse rating.

**What it catches.** A resistor that takes a pulse of known energy (an inrush limiter charging bulk capacitance, a bleeder or discharge resistor emptying a capacitor, a pre-charge resistor, a gate resistor of a large FET, a snubber resistor, a series resistor in front of a surge clamp) whose single-pulse or repetitive pulse rating at that duration is below it.

**Why it matters.** A resistor's continuous power rating says nothing about a millisecond pulse: for pulses shorter than a few hundred microseconds the heat cannot leave the element, and the limit is the element's mass and construction. Standard thick-film chips with small trimmed elements are the weakest; anti-surge thick film, thin-film MELF and wirewound take orders of magnitude more (Vishay: wirewound about 1000 times its rated power for 3 ms). A pre-charge resistor charging 1000 µF to 400 V absorbs 80 J.

**Example.** A 0603 100 Ω resistor as the pre-charge path of a 470 µF capacitor on a 48 V input: 0.54 J in a few tens of milliseconds, beyond any 0603's pulse curve.

**How to check.** For resistors in roles `InrushLimiter`, `Precharge`, `Discharge`, `Snubber`, `GateResistor` and `ConnectorSeries` with a computable pulse (`½ C V²`, `V² / R × t`, the surge standard of the project), compare with the series' pulse curve or a technology default, and report the margin.

**Fix.** A pulse-rated part (anti-surge thick film, MELF, wirewound, a ceramic composition resistor for high energy), several in series, or an NTC or active limiter.

**References.** Keys of the [PAS page](../pas/pas-1.md) reference list: V-PULSE12; V-MELF; P-ERJP; R-ESR; V-ICL (NTC energy ratings).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
