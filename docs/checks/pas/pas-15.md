# `PAS-15` Polarized capacitor where the voltage across it can reverse or is AC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-10, NET-24, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The voltage ranges of both nets, the capacitor's polarity.

**What it catches.** An electrolytic, tantalum or polymer capacitor whose two nets can swap order: a coupling capacitor between two signals biased at similar or changing levels, a capacitor between two rails that sequence in either order, a capacitor on an AC or bipolar signal. A fixed DC reversal is `DEC-12`'s.

**Why it matters.** Polarized capacitors tolerate at most a volt or so (tantalum: a small percentage of rating) in reverse; beyond it they leak, heat and, for MnO2 tantalum, can fail short. An audio coupling capacitor between a 0 V-biased input and a source that is sometimes 0 V and sometimes biased sees both directions.

**Example.** A 10 µF tantalum coupling an op-amp output biased at 2.5 V to a connector that another device biases at 5 V: reversed whenever the cable is plugged in.

**How to check.** For polarized capacitors, take both nets' voltage ranges (rails, project data, bias found by `NET-10`) and report when the anode can be below the cathode by more than the series' reverse limit.

**Fix.** A non-polarized capacitor (film, ceramic, a bipolar electrolytic), or a bias that keeps the polarity.

**References.** AVX-TECH (tantalum reverse limits: 10 % of rating up to 1 V at 25 °C, 1 % at 125 °C); NIC-AL.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
