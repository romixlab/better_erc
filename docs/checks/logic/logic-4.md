# `LOGIC-4` Total IO current per IC or bank

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-7, NET-8, IMP-10 |

<!-- berc:facts-end -->

**Looks at.** Load current per pin, simultaneous states.

**What it catches.** The sum of currents that a part's IOs source or sink at the same time exceeding the per-bank or per-package limit, although each pin stays within its own.

**Why it matters.** Datasheets limit not just each pin but the total through the supply and ground pins: the STM32G0B1 allows 15 mA per pin but 80 mA sourced by all IOs together (STM32G0B1 Table 22). Beyond that, VOH and VOL move out of spec on every pin of the bank, and the bond wires and on-chip supply rail degrade.

**Example.** Eight LEDs at 10 mA each driven high from one STM32 port plus two 10 mA status LEDs: 100 mA sourced, above the 80 mA total, although no pin is above 15 mA.

**How to check.** Estimate the load current of each output (LED resistor and forward voltage, pull-ups, input currents; `NET-7`), group per bank and supply pin (`IMP-10`), and sum for the worst simultaneous state (`NET-8`).

**Fix.** Sink instead of source where the limit is asymmetric, drive LEDs through transistors or an LED driver, lower the currents, or spread loads over banks.

**References.** STM32G0B1 Table 22; AN4899 §5.1.4.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
