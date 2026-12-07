# `PAS-34` Ferrite bead where an inductance is needed

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-6, NET-23, NET-24 |

<!-- berc:facts-end -->

**Looks at.** The bead's role (converter power stage, computed LC filter, low-frequency filter).

**What it catches.** A ferrite bead in a converter's power stage in place of an inductor, in an LC filter whose design used an inductance value, or as a filter for frequencies far below its resistive band (audio, low kHz).

**Why it matters.** A bead is built to be a resistor in its band: it dissipates noise instead of storing energy. Below the band it is a small inductance whose value is not specified and collapses with DC bias (by up to 90 % at half its rated current, ADI). A computed LC filter therefore has the wrong corner, and a bead in a power stage saturates.

**Example.** A "600 Ω" bead used as the inductor of a 1 MHz boost converter.

**How to check.** Report ferrite beads in roles `PowerInductor` and `LcFilter` (a filter whose design value is stated as an inductance in the project or a `required` entry), and beads filtering a net whose noise of interest is below the bead's specified band.

**Fix.** An inductor with a specified inductance and saturation current, or a bead chosen for the frequency band with its DC-bias curve.

**References.** TIAAI2; MUbead; ADI-AN1368.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
