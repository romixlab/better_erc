# `ANA-9` Op-amp driving a capacitive load without an isolation resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Op-amp output pins, capacitance on the output net, part data (stable load).

**What it catches.** An op-amp output connected straight to a capacitor, an ADC input, a long cable or a large gate, with no series resistor between the output and that load.

**Why it matters.** The op-amp's open-loop output resistance and the load capacitance add a pole inside the feedback loop; the phase margin drops and the stage rings or oscillates. Followers are the worst because their loop gain is highest. An ADC input is a switched capacitor that kicks the output at every sample; the amplifier then has to recover before the sample ends. The fix is a resistor of a few tens of ohms that isolates the capacitance from the loop, sized from the op-amp's output impedance.

**Example.** A follower with a 1 µF reservoir capacitor directly on its output feeding an ADC: the step response rings, and at certain loads it oscillates at hundreds of kHz; with 47 Ω in series the same circuit is stable. TI's note works the case of a 10 µF load on an OPA392.

**How to check.** For each op-amp output (by pin name and the library), sum the capacitors to ground on the net and note ADC pins and connectors there; flag them when no resistor separates the output from them, and compare the sum with the part's stable capacitive load from the library.

**Fix.** An isolation resistor (RISO, 10-100 Ω) between the output and the capacitance, with the feedback taken before it (or a second feedback path after it for DC accuracy); a part made for capacitive loads.

**References.** SBOA418 §3 (calculating the optimal isolation resistance), §4 (RO, RISO and capacitive load drive); SLOA020 §5 (capacitively loaded op amp, Figure 13); TLV9004 Figures 7-24, 7-25 (overshoot vs capacitive load).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
