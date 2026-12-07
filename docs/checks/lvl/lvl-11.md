# `LVL-11` Edge-accelerated auto-direction shifter driving push-pull signals into a load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Translator class, loads on its outputs.

**What it catches.** A TXS01xx-class translator (pass FET plus one-shot edge accelerators plus 10 kΩ pull-ups) whose outputs drive a pull-down, a long line or a capacitive load, used for push-pull signals such as SWD, UART or SPI.

**Why it matters.** The TXS drives an edge hard only for its one-shot (10-30 ns); after that the high is held by its internal 10 kΩ pull-up alone (SCEA044 §4, TXS0102 §7.3.5). A 10 kΩ pull-down on the far side makes a divider at half the rail; more than about 70 pF and the one-shot times out before the edge completes, leaving an RC ramp.

**Example.** B153A routes the target's SWD over the Type-C SBU lines through a TXS0102 (U203). Into B129A's 10 kΩ SWCLK pull-down and its 200 Ω + 5V6 zener protection, SWCLK highs reached only 2.3-2.5 V at 1 MHz and about 2.0 V at 4 MHz, and SWDIO highs ramped over microseconds (our bench tests, 12-13 Oct 2026). The rev B plan is a direction-controlled 2T45-class translator per line.

**How to check.** For every TXS-class part (`NET-7`), follow each channel's output side to its loads (`NET-10`): a resistor to ground or a rail, a connector (a cable), or a sum of input capacitances above the one-shot budget.

**Fix.** A direction-controlled translator (SN74AXC2T45, SN74LVC2T45, 1T45 per line) for push-pull signals; keep auto-direction parts for open-drain lines without heavy loads.

**References.** SCEA044 §4; TXS0102 §7.3.5; B153 rev B change list ("Rethink the SBU level shifter").

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
