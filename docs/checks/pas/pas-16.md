# `PAS-16` Cable-fed or hot-plugged power input with only low-ESR ceramics

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-23, NET-24, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Which inputs are cable-fed or hot-plugged (connector, project), the technology of every capacitor on the input net.

**What it catches.** A power input that arrives through a cable or is plugged live, whose input net has only MLCCs (and the regulators behind them), with no damping element: no electrolytic or polymer bulk capacitor with ESR, no series resistance, no clamp.

**Why it matters.** The cable's inductance and the ceramic capacitance form an LC tank with almost no damping. At plug-in the voltage overshoots to nearly twice the supply and rings, beyond the regulator's absolute maximum on 12 V and 24 V inputs. A capacitor with ESR (or a series resistor) damps it; a TVS clamps it. `PIN-14` is the missing bulk capacitor; this is bulk that cannot damp.

**Example.** A 24 V input on a terminal block with 2 × 10 µF X7R in front of a 36 V-rated buck: hot-plugged on a two-metre cable it peaks near 45 V.

**How to check.** For inputs marked cable-fed or hot-pluggable (connector power pins, project `kind = external`), report when every capacitor on the net is a ceramic and no damping element (a capacitor with ESR in the damping range, a series resistor, a TVS) is present.

**Fix.** An electrolytic or polymer bulk capacitor with suitable ESR in parallel, a TVS, or an RC damper.

**References.** LT-AN88 (ceramic input capacitors and hot plugging); PIN-14.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
