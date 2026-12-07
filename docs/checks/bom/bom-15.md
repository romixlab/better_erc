# `BOM-15` MPN not recommended for new designs, obsolete or single-source

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on a part lifecycle source (no FEATURES id yet |

<!-- berc:facts-end -->

**Looks at.** Lifecycle and sourcing data per MPN (a part database or distributor API).

**What it catches.** Parts whose vendor status is NRND, last-time-buy or obsolete, or that only one manufacturer makes with no pin-compatible second source.

**Why it matters.** A part going end of life forces a redesign at the worst time; a single-source part can stop production on an allocation. Knowing it at review allows a second footprint, a stock buy or another part.

**Example.** B153A uses the DPO2036 for CC/SBU overvoltage protection; the change list asks to re-evaluate it as single source, comparing TI TPD4S311A / TPD6S300A, ST TCPP01-M12 / TCPP03-M20 and discrete options.

**How to check.** Look each MPN up in a lifecycle source (cached), report status and the number of manufacturers.

**Fix.** Pick an active, multi-source part, or plan the risk (footprint for an alternative, stock).

**References.** JESD48 (product discontinuance notices); B153 rev B change list (DPO2036).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
