# `RATE-25` Capacitor ripple current rating below the RMS current it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, CFG-7, RPT-3 |

<!-- berc:facts-end -->

**Looks at.** The RMS current through the capacitor (converter input or output, PFC bulk, snubber), its ripple current rating at the frequency and temperature.

**What it catches.** A capacitor whose ripple current rating, at the circuit's frequency and the board's temperature, is below the RMS current it carries: a buck converter's input capacitors (about half the output current RMS at 50 % duty), a boost's output capacitors, PFC and rectifier bulk capacitors, snubber and resonant capacitors.

**Why it matters.** Ripple current heats a capacitor by `I² × ESR`. Electrolytics' lifetime is set by their core temperature, so ripple above the rating shortens it directly (Nichicon: the temperature rise grows with the square of the ripple ratio); polymers and MLCCs have ratings too, and a film capacitor's rating limits its self-heating. The ratings are given at a frequency and a temperature with multipliers for others.

**Example.** A 5 A buck from 12 V with a single MLCC at its input: about 2.5 A RMS through one part, whose vendor heating curve at the switching frequency allows less.

**How to check.** Compute the RMS current per capacitor role with `RPT-3` (shared between the parallel capacitors of the net by their impedance), apply the series' frequency and temperature multipliers to the rating, and report the margin below a ratio (default 1.0 for ceramics and polymers, 0.8 for wet electrolytics).

**Fix.** More capacitors in parallel, a part with a higher ripple rating (polymer, a larger case), or a lower ripple design.

**References.** Keys of the [PAS page](../pas/pas-1.md) reference list: NIC-AL (ripple heating `Δt = I²R / (βA)`); CDE-AL; VIS-FILM.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
