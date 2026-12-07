# `RATE-30` Film capacitor dV/dt rating below the circuit's slew

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-23, CFG-5, CFG-7, RPT-3 |

<!-- berc:facts-end -->

**Looks at.** The voltage slew and pulse across the capacitor (snubber, resonant, pulse discharge), its dV/dt rating.

**What it catches.** A film capacitor in a snubber, a resonant tank, a pulse-discharge or a gate-drive coupling position whose dV/dt (pulse rise) rating, adjusted for the actual pulse voltage, is below the slew it sees.

**Why it matters.** dV/dt limits the peak current through a metallised film's thin electrodes and their contacts; above it the contacts heat and the film self-heals repeatedly, losing capacitance until it fails. Vishay specifies the steepest allowed edge per series and lets it rise in proportion when the pulse is below the rated voltage; film-foil types take far more. A snubber across a fast SiC or GaN switch sees tens of kV/µs.

**Example.** A general-purpose metallised PET capacitor in an RC snubber on a 400 V SiC half-bridge.

**How to check.** For film capacitors in roles `Snubber`, `Resonant` and `Discharge`, compute the slew (switch transition times from part data or the project, the pulse voltage) and compare with the series' dV/dt scaled by `Urated / Upulse`.

**Fix.** A pulse-rated polypropylene series or a film-foil construction, or a slower edge.

**References.** Keys of the [PAS page](../pas/pas-1.md) reference list: VIS-FILM (du/dt definition and scaling).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
