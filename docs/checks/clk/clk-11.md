# `CLK-11` 32.768 kHz crystal with a CL or ESR the low-power oscillator cannot drive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Crystal CL and ESR, LSE drive settings.

**What it catches.** A 32 kHz crystal whose CL (12.5 pF types) or ESR needs more oscillator gain than the part's low-speed oscillator gives at the drive setting the firmware uses.

**Why it matters.** Low-speed oscillators have gm of a few µA/V to tens of µA/V (AN2867 §3.4) and selectable drive levels (STM32G0B1 Table 43, LSEDRV). A 12.5 pF crystal is robust but needs a higher drive; a 6-7 pF one is low power but sensitive to noise (AN2867 §4.1, Figure 12). Picking the crystal without checking means an RTC that stops in the cold, or more battery current than planned.

**Example.** A 12.5 pF, 70 kΩ ESR watch crystal on an STM32 with the LSE left at its lowest drive: gmcrit exceeds the low-drive Gm_crit_max, the LSE starts on most boards and not on some.

**How to check.** As `CLK-9` with the LSE's Gm_crit_max per drive setting (part data, `NET-7`) and the drive setting from the project.

**Fix.** A crystal from the vendor's compatible list (AN2867 Table 7), or a higher drive setting.

**References.** AN2867 §4.1, Table 5, Table 7; STM32G0B1 Table 43.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
