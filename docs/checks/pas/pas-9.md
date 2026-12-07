# `PAS-9` Passive that sings: audio-band excitation of a class 2 ceramic or an open-core inductor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-23, NET-24, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The converter's mode (PFM, burst, PWM in the audio band) or the load's pulse rate, the parts' dielectric and construction, the board's intent.

**What it catches.** Class 2 MLCCs and unshielded or drum-core inductors that carry ripple in the audio band: the outputs of converters that enter PFM or burst mode at light load, PWM dimming and motor drive at audio frequencies, class-D amplifier outputs, rails feeding pulsed loads (a GSM modem's 217 Hz bursts).

**Why it matters.** Class 2 ceramics change their dimensions with voltage (electrostriction) and bend the board; inductors' windings and cores move with the current. At audio frequencies this is heard as a whine or buzz: a product defect in consumer devices, and a sign of stress.

**Example.** A buck converter in pulse-skipping mode at 3 kHz at standby with 22 µF 1206 X5R output capacitors: the board hums in a quiet room.

**How to check.** For capacitors and inductors in the roles `OutputCap`, `InputCap`, `PowerInductor` of regulators whose part data names a light-load mode in the audio band (or a PWM frequency under 20 kHz from the project), report class 2 ceramics (not of a low-acoustic-noise series) and unshielded or drum-core inductors: as a suggestion, raised to a warning on a board whose intent is `audio`, where a whine is a product defect.

**Fix.** Forced PWM above 20 kHz, low-acoustic-noise MLCC series (Murata ZRA, ZRB, or KRM and KR3 with metal terminals), polymer or tantalum capacitors in the worst spot, moulded composite inductors.

**References.** TI-SSZTB09; MUR-NOISE; WE118 and TI946 (inductors, light-load ripple frequencies).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
