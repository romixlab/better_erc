# `PAS-12` Class 2 ceramic or polyester film in a high-dV/dt or high-AC-current position

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-6, NET-23, NET-24 |

<!-- berc:facts-end -->

**Looks at.** The capacitor's role (snubber, resonant, class-D filter, capacitive dropper) and technology.

**What it catches.** X7R and other class 2 ceramics or PET (polyester) film capacitors in RC snubbers across switches and diodes, resonant capacitors of LLC and other resonant converters, class-D output filters, and capacitive droppers on mains.

**Why it matters.** These positions carry large AC currents at high frequency. Class 2 ceramics have a dissipation factor of a few percent and lose capacitance with AC voltage; PET film's loss rises with frequency and temperature. The part heats, its value moves (detuning a resonant tank), and it fails early. C0G and polypropylene have losses a hundred times lower.

**Example.** A 1 nF X7R snubber across a flyback's primary switch: it runs hot and its capacitance falls with the 400 V ringing, so the snubber damps less than designed.

**How to check.** For capacitors in the roles `Snubber`, `Resonant`, `ClassDFilter` and `Dropper`, report class 2 dielectrics and PET film; the dV/dt and ripple ratings themselves are `RATE-30` and `RATE-25`.

**Fix.** C0G/NP0 ceramics (high-voltage C0G series exist) or polypropylene film.

**References.** VIS-FILM; KEM-X7R and KEM-C0G (dissipation factor).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
