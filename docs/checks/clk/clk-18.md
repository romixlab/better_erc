# `CLK-18` Clock fanned out without a buffer or series termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, NET-12 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Clock nets, loads per net.

**What it catches.** An oscillator or MCO/clock output driving two or more inputs directly, with no series resistor at the driver and no buffer.

**Why it matters.** Clock edges are fast; a branched route rings, and each load sees the reflections of the others. Double-clocking and jitter follow, and the oscillator's output stage may not be specified for the combined load. A clock buffer gives each load its own output, with a series resistor near the driver (CDCLVC1102 §8.1).

**Example.** A 25 MHz oscillator feeding an Ethernet PHY and an MCU's HSE input over a T-shaped route: the PHY links fine, the MCU's PLL occasionally loses lock.

**How to check.** Clock nets (oscillator outputs, MCO, `*CLK*` names, `NET-12`) with more than one input and no resistor in series at the driver (`IMP-1`).

**Fix.** A clock buffer (CDCLVC11xx class) or one series resistor per branch at the driver; daisy-chain only for low frequencies.

**References.** CDCLVC1102 §8.1, §9.2.1; Johnson & Graham chapter 11.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-18` reports on it.

### `clk-18_clock_fan_out`

<div class="berc-sheet" markdown>
![The test schematic clk-18_clock_fan_out](../../assets/schematics/clk-18_clock_fan_out.svg#only-light){ width="2907" }
![The test schematic clk-18_clock_fan_out](../../assets/schematics/clk-18_clock_fan_out-dark.svg#only-dark){ width="2907" }
</div>

```text
  suggestion CLK-18 #a1g    X1.3 (OUT) drives the clock /CLK25 straight into 2 loads (U2.3 (XI) and U3.3 (OSC_IN)): a branched route rings and each load sees the others' reflections
                            net /CLK25, pin X1.3
                            related: pin U2.3, pin U3.3
                            fix: a clock buffer (CDCLVC11xx class), or one series resistor per branch at the driver; daisy-chain only for low frequencies
  suggestion CLK-18 #ekp    U1.3 (PA8/RCC_MCO) drives the clock /MCO_OUT straight into 2 loads (U6.3 (XI) and U7.3 (XI)): a branched route rings and each load sees the others' reflections
                            net /MCO_OUT, pin U1.3
                            related: pin U6.3, pin U7.3
                            fix: a clock buffer (CDCLVC11xx class), or one series resistor per branch at the driver; daisy-chain only for low frequencies
```

CLK-18 also fires on the test schematics of other checks: `eth-12_software_clocks`, `lay-29_bus_lengths`, `lay-45_stubs`, `logic-3_fan_out`.

<!-- berc:generated-end -->
