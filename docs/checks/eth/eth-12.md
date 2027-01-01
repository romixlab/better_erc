# `ETH-12` PHY reset released early, or without a pull

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-10 |

**Missing:** clock generators whose output enable an MCU drives.

**Data it needs:** graph, part classes, values, rails, pin roles, part data, signal following. **Folds in:** [`SEQ-8`](../seq/seq-8.md).

<!-- berc:facts-end -->

**Looks at.** The PHY's clock input and what drives it, the enable of an oscillator there, and the pulls, capacitors and drivers on the PHY's reset pin. Clock outputs that wait for software come from the MCU pin data and the part data ([`late_clock`](../../part-database.md#clock-outputs-that-wait-for-software)). The same is read on other ICs with a reference clock and a reset input.

**What it catches.** A PHY reset that rises before the PHY's clock runs: the clock comes from an output of an MCU, a processor or a clock generator that software has to set up, or from an oscillator that an MCU has to enable, and nothing holds the reset low until then. Also a reset that only a resistor and a capacitor act on, or only a pull-up, and that ends before the time the datasheet asks for after the supply is valid.

**Why it matters.** The PHY samples its straps and starts its PLL when reset is released; without a clock it latches garbage or never starts. The LAN8720A needs a hardware reset after power-up, held for at least 25 ms after the supplies are valid, with the clock already present on XTAL1/CLKIN; the DP83867 wants XI stable for at least 1 µs during the reset pulse. A floating reset follows whatever the MCU pin does in its own reset and boot.

**Example.** LAN8720A clocked from an STM32's MCO output, nRST wired to a GPIO with no pull-down: the PHY comes out of power-on reset with no clock, MCO starts only when firmware configures it, and link works only after a soft reset of the PHY that the firmware happens to do.

**How to check.** Follow the clock input of each PHY to its source. A crystal or an oscillator that runs with the supply passes. An MCU pin with a clock output among its functions gives no clock before firmware sets it up, and an oscillator with its enable pulled to off gives none before an MCU pin enables it. Clock outputs that the part data lists are the third case: `CLKOUT0` of an AM62x, or a Si5351 sold without a configuration. In those cases the reset pin has to be held low by a pull-down, or set by another part such as a supervisor. A capacitor to ground on the reset delays it, and is not judged against the clock, as the time that firmware takes is not known.

Where the part data gives the least time of the reset after power-up, a reset with nothing but resistors, capacitors, diodes, push buttons and test points on it is compared with that time. The reset ends when its capacitors, charged through the pull-up, reach the input level at which the datasheet has it released: 10 kΩ and 100 nF from 3.3 V to 1.90 V take 0.86 ms, and 25 ms are asked for. The supply is taken to rise at once and the pull-up inside the PHY is left out, so the real time after a valid supply is shorter. No capacitor means no delay. A value that does not read, a pull-up to a rail that does not supply the PHY, or a capacitor without a pull-up outside is not judged. A reset pin without a pull-up is `CLK-5`.

Another IC with such a clock at its crystal or reference input and a reset that nothing holds is a candidate for review: a USB hub on a processor's clock output may or may not start from a clock that comes late. Inputs named `MCLK`, as on audio codecs, are left out, and so are MCUs, FPGAs and logic whose reset only clears it, such as `SRCLR` of a shift register.

**Fix.** Pull the PHY reset low and release it from firmware after the clock runs, or use a free-running crystal on the PHY; add a supervisor, or an RC long enough for the datasheet, if no GPIO is free.

**References.** LAN8720A §3.8.5.1 (hardware reset required after power-up, clock during reset), §5.5.3 (table 5-8: 25 ms after the supplies, 100 µs for a later reset); DP83867 §6.6 (power-up timing), §6.7 (reset timing, T4: XI stable during reset); SNLA079 §11.1; TI *AM62x, AM62Ax, AM62D-Q1 and AM62Px Hardware Design Considerations*, SPRAD21J, §6.1.3.2 and p. 56-57 (`CLKOUT0` after software, `WKUP_CLKOUT0` after reset), [ti.com/lit/pdf/sprad21](https://www.ti.com/lit/pdf/sprad21); Skyworks *Si5351A/B/C-B* rev. 1.3, p. 4 and §6.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-12` reports on it.

### `eth-12_reset_before_clock`

<div class="berc-sheet" markdown>
![The test schematic eth-12_reset_before_clock](../../assets/schematics/eth-12_reset_before_clock.svg#only-light){ width="3367" }
![The test schematic eth-12_reset_before_clock](../../assets/schematics/eth-12_reset_before_clock-dark.svg#only-dark){ width="3367" }
</div>

```text
  warning    ETH-12 #g7z    R1 holds up U1.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U1.5 (XTAL1/CLKIN) comes from U9.67 (PA8), which gives none before firmware sets it up: it reads its straps and starts its PLL without a clock
                            pin U1.15
                            related: part R1, pin U1.5, pin U9.67
                            clock output of U9.67 = off in reset (vendor MCU pin data)
                            fix: a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator
  warning    ETH-12 #95d    nothing on the board holds U2.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U2.5 (XTAL1/CLKIN) comes from X1, off until U9.81 (PD0) enables it at X1.1 (EN): it reads its straps and starts its PLL without a clock
                            pin U2.15
                            related: part X1, pin U2.5, pin U9.81, pin X1.1
                            enable of X1 = off in reset (derived the pull on its enable)
                            fix: a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator
  warning    ETH-12 #bpa    nothing holds U4.15 (~{RST}) low at power-up, and the datasheet wants the reset held for at least 25 ms after the supply is valid
                            pin U4.15
                            related: net +3V3, part R4
                            least reset time = 25 ms (datasheet DS00002165B table 5-8 p. 59, table 5-4 p. 56)
                            reset ends by = 1.9 V (datasheet DS00002165B table 5-8 p. 59, table 5-4 p. 56)
                            R4 = 10k (sch eth-12_reset_before_clock.kicad_sch)
                            fix: a larger capacitor on the reset, a supervisor, or a GPIO with a pull-down that releases it after 25 ms
                            input in1:eb4a86f2d8b261c1
  warning    ETH-12 #zt6    nothing holds U5.15 (~{RST}) low at power-up, and the datasheet wants the reset held for at least 25 ms after the supply is valid
                            pin U5.15
                            related: net +3V3, part R5
                            least reset time = 25 ms (datasheet DS00002165B table 5-8 p. 59, table 5-4 p. 56)
                            reset ends by = 1.9 V (datasheet DS00002165B table 5-8 p. 59, table 5-4 p. 56)
                            R5 = 10k (sch eth-12_reset_before_clock.kicad_sch)
                            fix: a larger capacitor on the reset, a supervisor, or a GPIO with a pull-down that releases it after 25 ms
                            input in1:17a1e341cc3c95fa
```

### `eth-12_reset_time`

<div class="berc-sheet" markdown>
![The test schematic eth-12_reset_time](../../assets/schematics/eth-12_reset_time.svg#only-light){ width="1814" }
![The test schematic eth-12_reset_time](../../assets/schematics/eth-12_reset_time-dark.svg#only-dark){ width="1814" }
</div>

```text
  warning    ETH-12 #00v    C1 and R1 release U1.19 (~{RST}) within 0.857 ms of the supply, and the datasheet wants the reset held for at least 25 ms
                            pin U1.19
                            related: net +3V3, part C1, part R1
                            least reset time = 25 ms (datasheet LAN8740A-1.1 table 5.8 p. 130, table 5.5 p. 128)
                            reset ends by = 1.9 V (datasheet LAN8740A-1.1 table 5.8 p. 130, table 5.5 p. 128)
                            C1 = 100n (sch eth-12_reset_time.kicad_sch)
                            R1 = 10k (sch eth-12_reset_time.kicad_sch)
                            fix: a larger capacitor on the reset, a supervisor, or a GPIO with a pull-down that releases it after 25 ms
                            input in1:68473f3dda7f3408
  warning    ETH-12 #06z    nothing holds U3.19 (~{RST}) low at power-up, and the datasheet wants the reset held for at least 25 ms after the supply is valid
                            pin U3.19
                            related: net +3V3, part R3
                            least reset time = 25 ms (datasheet LAN8740A-1.1 table 5.8 p. 130, table 5.5 p. 128)
                            reset ends by = 1.9 V (datasheet LAN8740A-1.1 table 5.8 p. 130, table 5.5 p. 128)
                            R3 = 10k (sch eth-12_reset_time.kicad_sch)
                            fix: a larger capacitor on the reset, a supervisor, or a GPIO with a pull-down that releases it after 25 ms
                            input in1:2c4b1f57bc63cbe5
```

### `eth-12_software_clocks`

```text
  warning    ETH-12 #z54    R1 holds up U1.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U1.5 (XI/CLKIN) comes from U10.A18 (CLKOUT0), which gives none before software sets it up: it reads its straps and starts its PLL without a clock
                            pin U1.15
                            related: part R1, pin U1.5, pin U10.A18
                            clock output U10.A18 (CLKOUT0) = off in reset (datasheet SPRAD21J p. 56, available after the software configures it)
                            fix: a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator
  warning    ETH-12 #ayq    R2 holds up U2.15 (~{RST}), so the PHY leaves its reset with the supply, while its clock at U2.5 (XI/CLKIN) comes from U11.10 (CLK0), which gives none before software sets it up: it reads its straps and starts its PLL without a clock
                            pin U2.15
                            related: part R2, pin U2.5, pin U11.10
                            clock output U11.10 (CLK0) = off in reset (datasheet Si5351-B-1.3 table of part numbers p. 4 (blank), section 6 p. 20)
                            fix: a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator
  warning    ETH-12 #ajp    R5 holds up U5.26 (~{RESET}), so U5 leaves its reset with the supply, while its clock at U5.33 (XTALIN/CLKIN) comes from U11.9 (CLK1), which gives none before software sets it up: it reads its straps and starts its PLL without a clock
                            pin U5.26
                            related: part R5, pin U5.33, pin U11.9
                            clock output U11.9 (CLK1) = off in reset (datasheet Si5351-B-1.3 table of part numbers p. 4 (blank), section 6 p. 20)
                            fix: a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a free-running oscillator
```

<!-- berc:generated-end -->
