# `MEM-10` DDR RESET_n or CKE without a defined level at power-up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist, NET-5 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** DRAM pin functions, resistors to ground.

**What it catches.** DDR3/DDR4 RESET_n or CKE nets with no pull-down, so their level while the controller is unpowered or in reset is undefined.

**Why it matters.** The DRAM power-up sequence wants RESET_n low while the supplies ramp and CKE low until the controller starts initialisation. The controller's pins are not driven until its own IO supply and reset are up; a floating RESET_n or CKE during that window lets the DRAM start in an undefined state, which shows as a board that fails to train once in a few hundred cold boots. RESET_n is a CMOS input referenced to VDD (0.8 · VDD for a high), not an SSTL line, so a plain pull-down is fine.

**Example.** An STM32MP135 with DDR3L where the designer left both pins as direct controller connections: AN5692 §4.4 lists a 10 kΩ pull-down on DDR_RESETN and on DDR_CKE as required.

**How to check.** For each DRAM: RESET_n and CKE must reach a resistor to ground (or the project file marks the controller pin as low from power-up on). State that only where the datasheet of the controller says so:

```toml
[parts.U1.holds]
DDR_CKE = "low"
```

A pull-down that firmware turns on does not count, as it comes too late.

**Fix.** 10 kΩ pull-downs on RESET_n and CKE, near the DRAM.

**References.** AN5692 §4.4 (10 kΩ pull-down on DDR_RESETN and DDR_CKE); SPRABI1 §3.3.5 (reset pin, CMOS levels); JESD79-3 (power-up and initialisation sequence).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-10` reports on it.

### `mem-10_ddr_reset_cke`

<div class="berc-sheet" markdown>
![The test schematic mem-10_ddr_reset_cke](../../assets/schematics/mem-10_ddr_reset_cke.svg#only-light){ width="2918" }
![The test schematic mem-10_ddr_reset_cke](../../assets/schematics/mem-10_ddr_reset_cke-dark.svg#only-dark){ width="2918" }
</div>

```text
  warning    MEM-10 #8ps    DRAM U2: U2.5 (CKE) (/DDR_CKE) has no pull-down: CKE must be low until the controller starts initialisation, and the controller drives nothing until its own supply and reset are up
                            net /DDR_CKE, part U2, pin U2.5
                            fix: 10 kΩ pull-downs on RESET_n and CKE, near the DRAM
  warning    MEM-10 #xe9    DRAM U3: U3.4 (~{RESET}) (/DDR_RESETN2) has no pull-down: RESET_n must be low while the supplies ramp, and the controller drives nothing until its own supply and reset are up
                            net /DDR_RESETN2, part U3, pin U3.4
                            fix: 10 kΩ pull-downs on RESET_n and CKE, near the DRAM
```

### `mem-10_held_from_power_up`

<div class="berc-sheet" markdown>
![The test schematic mem-10_held_from_power_up](../../assets/schematics/mem-10_held_from_power_up.svg#only-light){ width="1517" }
![The test schematic mem-10_held_from_power_up](../../assets/schematics/mem-10_held_from_power_up-dark.svg#only-dark){ width="1517" }
</div>

```text
  warning    MEM-10 #ygv    DRAM U3: U3.5 (CKE) (/DDR_CKE2) has no pull-down: CKE must be low until the controller starts initialisation, and the controller drives nothing until its own supply and reset are up
                            net /DDR_CKE2, part U3, pin U3.5
                            fix: 10 kΩ pull-downs on RESET_n and CKE, near the DRAM
  warning    MEM-10 #p0w    DRAM U3: U3.4 (~{RESET}) (/DDR_RESETN2) has no pull-down: RESET_n must be low while the supplies ramp, and the controller drives nothing until its own supply and reset are up
                            net /DDR_RESETN2, part U3, pin U3.4
                            fix: 10 kΩ pull-downs on RESET_n and CKE, near the DRAM
```

<!-- berc:generated-end -->
