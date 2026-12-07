# `PAS-13` Switching regulator output capacitor technology not what its compensation assumes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-6, NET-7, NET-23, NET-24, CFG-5, CFG-6 |

<!-- berc:facts-end -->

**Looks at.** The regulator's compensation type from its part data or `required`, the technology and ESR of the output capacitors.

**What it catches.** A switching regulator whose loop relies on the ESR zero of an electrolytic or tantalum output capacitor (many voltage-mode and some constant-on-time designs, type II compensation) fitted with ceramics only, or a part made for ceramic outputs (internally compensated current mode with a fixed zero) fitted with a high-ESR bulk capacitor alone.

**Why it matters.** The output capacitor's ESR puts a zero in the loop. Remove it by swapping to MLCCs and the loop loses phase margin and rings or oscillates; constant-on-time parts without ripple injection need some ESR ripple to switch cleanly. The other way round, a high-ESR capacitor on a part designed for ceramics adds ripple and a zero the compensation did not plan for. LDOs are `RAIL-8`'s.

**Example.** A voltage-mode buck controller reference design with a 220 µF electrolytic, rebuilt with 2 × 47 µF MLCCs to save height: it oscillates at light load.

**How to check.** From the regulator's part data (`regulator.compensation`, a `required` entry on its output with an `esr` window or a `technology` set) and the output capacitors found by role `OutputCap`, compare the parallel ESR with the window, or the technologies with the set.

**Fix.** The capacitor technology the design was compensated for, a different compensation network, or ripple injection for COT parts.

**References.** TI-SLVA115 (ESR and stability); the regulator's datasheet, output capacitor section.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
