# `BOOT-10` FPGA configuration pin floating or without its pull

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, IMP-10 |

**Missing:** AMD FPGAs, and Intel FPGAs other than the MAX 10; the mode of an FPGA without a flash on its configuration port, which a controller or a cable loads.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The configuration pins that the part data of an FPGA gives a rule for, the resistors on them, and what else is on their nets. For the mode pins, also the flash memory whose chip select is on the configuration port.

**What it catches.** Three faults, each as one finding per FPGA:

- a configuration pin without the external pull that the configuration guide asks for, with nothing else on its net that could hold it. A pin pulled the wrong way counts too.
- a mode pin with a pull-down above the value that the guide allows for a low.
- a flash memory on the configuration port that the FPGA does not read: the mode pins select a mode in which a controller sends the configuration, or no mode at all, or a bus width with data lines that do not reach the flash.

| FPGA | Pins |
|---|---|
| Efinix T8 | CDONE, CRESET_N, TEST_N and CSI need a pull-up. SS_N high reads the flash, SS_N low waits for a controller, and CBUS[2:0] sets the width |
| Intel MAX 10 | nCONFIG, nSTATUS and CONF_DONE need a pull-up; nCONFIG may be straight on the supply |
| Lattice ECP5 | CFGMDN[2:0] need a pull-down of 500 Ω or less for a low. They read the flash at 010 |
| Lattice iCE40 | CRESET_B needs a pull-up when nothing drives it. SPI_SS high reads the flash |

**Why it matters.** FPGA configuration is a handshake on open-drain and weakly pulled pins. The CFGMDN pins of an ECP5 have weak internal pull-ups, so a low needs an external pull-down under 500 Ω. CRESET_B of an iCE40 has no internal pull-up at all. CDONE of a T8 is an open drain, and the FPGA enters user mode only once it reads high. Missing pulls give an FPGA that configures on the bench and not in the cold, or a DONE that never reaches the level a supervisor waits for. Other FPGAs have the same kinds of pins under other names: the mode selects MSEL or CFG, nCONFIG or PROGRAM_B, nSTATUS or INIT_B, CONF_DONE or DONE, PUDC_B, nCE and nCEO.

**Example.** An ECP5 board has CFGMDN0 and CFGMDN2 at ground through 10 kΩ. Against the internal pull-ups the pins can read high, and the FPGA does not start from its SPI flash.

**How to check.** Read the configuration guide's pin table, and compare each pull with it: present, in the right direction and within the stated value. An open-drain output needs its resistor even if an MCU reads it, because the pull-up inside the MCU depends on firmware. For an input, another IC, a connector, a transistor or a latching switch on the net counts as a driver, and better_erc then stays quiet. A push button does not: it leaves the pin open at power-up. It knows only the families above: other FPGAs, such as AMD 7 series and Intel Cyclone, need a `[[part.config_pins]]` table first, see [The part database](../../part-database.md#fpga-configuration-pins).

A flash memory with its chip select on the configuration port says which mode the board needs. The mode pins are read at power-up: a pin without anything outside reads the level of its pull inside, and a connector or a button leaves the level to the resistors. A mode pin that another chip or a transistor can set has no certain level. Neither has one with a resistor too weak to be sure against the pull inside: above 8 kΩ for the T8, 6 kΩ for the iCE40 UltraPlus, 500 Ω for the ECP5. For the other iCE40 only a straight tie counts. The finding then stays away unless the other mode pins decide it. A board without a flash on the configuration port is not judged: whether its mode pins fit the controller or the cable that loads the FPGA is left to the reader.

CONFIG_SEL of a MAX 10 needs a pull only in a design with two configuration images, which the schematic does not tell: it is not judged.

**Fix.** The pulls from the configuration guide's reference schematic, with values as stated there.

**References.** Efinix T8 data sheet DST8 v5.1, tables 33, 36, 71 and 72; Lattice FPGA-DS-02008 tables 4.5 and 4.13; Efinix AN 006 "Configuring Trion FPGAs", table 5; Lattice FPGA-TN-02039 §4.6.1; Lattice FPGA-TN-02001 §5; Intel PCG-01018, table 2.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-10` reports on it.

### `boot-10_fpga_configuration_pins`

<div class="berc-sheet" markdown>
![The test schematic boot-10_fpga_configuration_pins](../../assets/schematics/boot-10_fpga_configuration_pins.svg#only-light){ width="2667" }
![The test schematic boot-10_fpga_configuration_pins](../../assets/schematics/boot-10_fpga_configuration_pins-dark.svg#only-dark){ width="2667" }
</div>

```text
  error      BOOT-10 #5m1   U1 has no external pull-up at U1.34 (CDONE), which its configuration guide asks for: the FPGA may not configure
                            part U1
                            related: pin U1.34
                            U1.34 rule = DST8 table 71 p. 48 (partdb builtin:efinix/t8.toml T8Q144)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
  error      BOOT-10 #syy   R8 and R10 at U3.R4 (CFG_2) and U3.U4 (CFG_0) are above 500 Ω, the largest pull-down that U3 is sure to read low: against the pull-up inside, a mode pin can read high and select another configuration mode
                            part U3
                            related: part R8, part R10, pin U3.R4, pin U3.U4
                            U3.R4 rule = FPGA-TN-02039 section 4.6.1 p. 15 (partdb builtin:lattice/ecp5.toml ECP5)
                            U3.U4 rule = FPGA-TN-02039 section 4.6.1 p. 15 (partdb builtin:lattice/ecp5.toml ECP5)
                            fix: pull-downs below 500 Ω, or the pins straight to ground
                            input in1:60aa86300c0db14d
  error      BOOT-10 #j0e   U5 has no external pull-up at U5.8 (CRESET_B), which its configuration guide asks for: the FPGA may not configure
                            part U5
                            related: pin U5.8
                            U5.8 rule = FPGA-TN-02001 section 5 p. 14, 10 kΩ where nothing or an open drain drives it (partdb builtin:lattice/ice40.toml iCE40 UltraPlus)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
  error      BOOT-10 #ph0   U9 has no external pull-up at U9.8 (CRESET_B), which its configuration guide asks for: the FPGA may not configure
                            part U9
                            related: pin U9.8
                            U9.8 rule = FPGA-TN-02001 section 5 p. 14, 10 kΩ where nothing or an open drain drives it (partdb builtin:lattice/ice40.toml iCE40 UltraPlus)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
```

### `boot-10_max_10_pins`

<div class="berc-sheet" markdown>
![The test schematic boot-10_max_10_pins](../../assets/schematics/boot-10_max_10_pins.svg#only-light){ width="921" }
![The test schematic boot-10_max_10_pins](../../assets/schematics/boot-10_max_10_pins-dark.svg#only-dark){ width="921" }
</div>

```text
  error      BOOT-10 #xdf   U1 has no external pull-up at U1.4 (IO/nSTATUS) and U1.5 (IO/CONF_DONE), which its configuration guide asks for: the FPGA may not configure
                            part U1
                            related: pin U1.4, pin U1.5
                            U1.4 rule = PCG01018 table 2 p. 7: 10 kΩ (partdb builtin:intel/max10.toml MAX 10)
                            U1.5 rule = PCG01018 table 2 p. 5: 10 kΩ to VCCIO of bank 8 (partdb builtin:intel/max10.toml MAX 10)
                            fix: a pull-up at each of these pins, with the value of the configuration guide
                            input in1:b0a2e9e1c7285659
```

### `boot-10_mode_pins`

<div class="berc-sheet" markdown>
![The test schematic boot-10_mode_pins](../../assets/schematics/boot-10_mode_pins.svg#only-light){ width="2195" }
![The test schematic boot-10_mode_pins](../../assets/schematics/boot-10_mode_pins-dark.svg#only-dark){ width="2195" }
</div>

```text
  error      BOOT-10 #20y   U12 does not load its configuration from the flash U13 at its SPI_SS: its mode pins select SPI slave, in which it waits for a controller to send the configuration
                            part U12
                            related: part R8, part U13, pin U12.16
                            U12 modes = FPGA-TN-02001 section 3 p. 10, table 9.1 p. 19; 6 kΩ stays below 0.8 V (FPGA-DS-02008 table 4.13 p. 34) with the largest pull-up current of 128 µA (table 4.5 p. 32) (partdb builtin:lattice/ice40.toml iCE40 UltraPlus)
                            fix: the levels of a mode that reads the flash, such as SPI master: SPI_SS high
                            input in1:696dd38e5d0e8330
  error      BOOT-10 #8vx   U1 does not load its configuration from the flash U2 at its SS_N: its mode pins select SPI passive x1, in which it waits for a controller to send the configuration
                            part U1
                            related: part R1, part U2, pin U1.30, pin U1.33, pin U1.71, pin U1.72
                            U1 modes = AN006 table 5 p. 10, table 3 p. 8; DST8 table 29 p. 31: SS_N and CBUS are read with a weak pull-up inside; 8 kΩ stays below 0.8 V (table 33 p. 33) against 27 kΩ (table 36 p. 33) to 3.47 V (partdb builtin:efinix/t8.toml T8Q144)
                            fix: the levels of a mode that reads the flash, such as SPI active x1: SS_N, CBUS2, CBUS1 and CBUS0 high
                            input in1:0aef5716245a3b6f
  error      BOOT-10 #zp9   U3 does not load its configuration from the flash U4 at its SS_N: its mode pins select SPI active x4, but U3.19 (CDI3) and U3.20 (CDI2) do not reach the flash
                            part U3
                            related: part R2, part R3, part U4, pin U3.19, pin U3.20, pin U3.30, pin U3.33, pin U3.71, pin U3.72
                            U3 modes = AN006 table 5 p. 10, table 3 p. 8; DST8 table 29 p. 31: SS_N and CBUS are read with a weak pull-up inside; 8 kΩ stays below 0.8 V (table 33 p. 33) against 27 kΩ (table 36 p. 33) to 3.47 V (partdb builtin:efinix/t8.toml T8Q144)
                            fix: the levels of a mode that reads the flash, such as SPI active x1: SS_N, CBUS2, CBUS1 and CBUS0 high
                            input in1:af9a8e6f69d50e71
```

BOOT-10 also fires on the test schematics of other checks: `seq-8_reset_by_rc`.

<!-- berc:generated-end -->
