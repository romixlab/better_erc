# `SEQ-7` Multi-rail part whose datasheet orders its supplies, with nothing enforcing the order

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Per-part supply order (library), rail sources and enables.

**What it catches.** A SoC, FPGA, DDR memory or PMIC-fed processor whose datasheet specifies the order of its supply rails (or a maximum difference between them during ramps), on a board where those rails start independently: all ENs tied to the input, no PG chain, no sequencer.

**Why it matters.** Wrong order forward-biases internal diodes between domains, draws large currents through IO structures, latches up, or leaves IO pads in undefined states during start-up. The datasheet's power-up diagram is not a suggestion: parts outside it are out of spec, and the failure may be a slow degradation instead of a dead board.

**Example.** AM335x: Figures 6-2 to 6-6 of the datasheet give the power-up order of the RTC, 1.8 V, DDR, 3.3 V and core supplies, with PWRONRSTn released last, and note H adds that VDDS must come up before the other 1.8 V supplies when they come from separate regulators. Four bucks with EN tied to 5 V start in whatever order their soft starts give.

**How to check.** The library carries each part's rail order; from the power structure and the EN/PG chains (`NET-8`) derive the start-up order on the board, or report that nothing controls it.

**Fix.** A PMIC made for the part, or EN of each regulator from the previous one's PG (SLVA470 §2), or a sequencer; the power-down order too (AM335x §6.1.2).

**References.** AM335x §6.1 (Figures 6-2 to 6-6, power-up sequencing), §6.1.2 (power-down sequencing); SLVA470 §2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
