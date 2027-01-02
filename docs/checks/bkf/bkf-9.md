# `BKF-9` Connector pin can feed an unpowered board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-10, NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Connectors without a contact on a rail, and the ways from their signal contacts through resistors to pins with clamp diodes, diodes and body diodes into a rail.

**What it catches.** Pins on a connector that the device on the other side can drive while this board has no power, with a path from the pin into one of this board's rails: op-amp and MCU input clamps, the body diode of a pull-up PMOS, ESD diodes to a rail.

**Why it matters.** A test adapter, a debug probe or a sensor box is powered on its own and does not know whether the board it connects to is. Each path powers part of the board through a pin: the board half-starts, the external device sees a load on its signals, and the clamps may carry more current than they are rated for.

**Example.** A debug adapter must not be powered by the device under test. Three kinds of path break this: the analog buffer's input clamps on the IO lines (255 Ω) and on RX, SDA and SCL (1.25 kΩ) into the buffer's 5 V supply; the body diode of each IO pull-up PMOS into the IO voltage rail (through 10 kΩ); and signals that go straight to MCU pins through 255 Ω into 3.3 V.

**How to check.** A connector with no contact on a rail, also not through a ferrite, a fuse, a switch or a resistor of up to 10 Ω (`BKF-10.supply_ohms_max`), brings the device behind it no supply. That device has one of its own and may be on while this board is off. A connector with fewer than `signals_min` (2) signal nets may lead to a button or a contact and is left out, and so is a card socket. `signals_min` (2) and `reference_ohms_max` (4.7 kΩ) are chosen values.

A contact that a rail feeds through a resistor of up to `reference_ohms_max` (4.7 kΩ), with no other use on the board, also counts as a supply. It is a reference voltage, such as VTref of a debug connector (`DBG-19`): the outputs of the probe follow it and drive nothing while the board is off. A signal with a pull-up does not count, because another part is on it or a resistor leads on.

A debug connector is one that carries the data and clock lines of a debug port. Without a rail or a reference voltage on it, the probe cannot tell that the board is off, and the finding says so. A line with a reset input on it is left out there, because a probe only pulls a reset low.

From each contact, follow the series resistors (`NET-10`) to the pins with a clamp diode, by the rule of `BKF-1`, and to diodes and body diodes into a rail. The high level is assumed to be that of the pin's own rail. The current is that level less 0.7 V over the resistance, reported above `off_current_max` (100 µA). The contacts of one connector are one finding. It also gives the sum of the currents into each part that takes more than one line, and says when the sum is above what all its clamp diodes stand together (`injection_current_total` in the [part data](../../part-database.md)). Op-amps, analog switches, and transceivers without part data are not judged.

The schematic does not say that the device on the connector has its own supply, so each finding is a warning, not the catalogue's error. The [project file](../../project-file.md) can state it for each connector with `own_supply` in `[connectors.J1]`. With `false` the part on the connector is passive, such as a piezo element, and the check skips the connector. With `true` the finding is an error, also on a connector with one signal or with a contact on a rail.

**Fix.** Op-amps and buffers with powered-off-safe inputs (Ioff, over-voltage tolerant), large series resistance, pull-up switches built from back-to-back FETs so no body diode reaches the rail. On a debug connector, a contact on the supply of the debug pins (VTref).

**References.** SSZTAP0; SZZA036 §4.6.20, §4.7 "Live-Insertion Specifications"; SLVAE57 §6.6.1 "Back-to-Back FET Driving Ideal Diode Controllers"; PIC32MZ EF datasheet DS60001320H table 37-10 (input injection current, each pin and all together).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BKF-9"]`, or for one run with `--set BKF-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BKF-9.off_current_max` | 0.0001 A | the current a line may push into a rail that is off: the leakage that logic with Ioff is allowed |
| `BKF-9.signals_min` | 2 | the fewest signal nets on a connector that a device with its own supply is assumed behind; one signal beside ground may be a button or a sensor contact |
| `BKF-9.reference_ohms_max` | 4700 Ω | the largest resistor from a rail to a contact with no other use that counts as a supply or a reference voltage for the device on the connector |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-9` reports on it.

### `bkf-9_clamp_total`

```text
  warning    BKF-9 #3my     J1 carries no supply, so the device on it has one of its own: while this board is off, a high level on J1.2 (Pin_2), J1.3 (Pin_3), J1.4 (Pin_4), J1.5 (Pin_5), J1.6 (Pin_6), J1.7 (Pin_7) and 4 more feeds +3V3 through the clamp diodes of U1.3 (RB0), U1.4 (RB1), U1.5 (RB2), U1.6 (RB3), U1.7 (RB4), U1.8 (RB5) and 4 more, up to 2.6 mA a line, 26 mA in all into U1, above the 20 mA that its clamp diodes stand together (estimate)
                            part J1
                            related: net +3V3, part U1, pin J1.2, pin J1.3, pin J1.4, pin J1.5, pin J1.6, pin J1.7, pin J1.8, pin J1.9, pin J1.10, pin J1.11, pin U1.3, pin U1.4, pin U1.5, pin U1.6, pin U1.7, pin U1.8, pin U1.9, pin U1.10, pin U1.11, pin U1.12
                            supply behind J1 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            U1.3 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.4 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.5 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.6 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.7 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.8 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.9 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.10 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.11 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1.12 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U1 total clamp current allowed = 20 mA (datasheet DS60001320H table 37-10 p. 632, parameter DI60c)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back
                            input in1:9515d8b418cdff5f
  warning    BKF-9 #k7x     J2 carries no supply, so the device on it has one of its own: while this board is off, a high level on J2.2 (Pin_2), J2.3 (Pin_3), J2.4 (Pin_4) and J2.5 (Pin_5) feeds +3V3 through the clamp diodes of U2.3 (RB0), U2.4 (RB1), U2.5 (RB2) and U2.6 (RB3), up to 2.6 mA a line, 10.4 mA in all into U2 (estimate)
                            part J2
                            related: net +3V3, part U2, pin J2.2, pin J2.3, pin J2.4, pin J2.5, pin U2.3, pin U2.4, pin U2.5, pin U2.6
                            supply behind J2 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            U2.3 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U2.4 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U2.5 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U2.6 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U2 total clamp current allowed = 20 mA (datasheet DS60001320H table 37-10 p. 632, parameter DI60c)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back
                            input in1:c00e57101e461955
```

### `bkf-9_driven_while_off`

<div class="berc-sheet" markdown>
![The test schematic bkf-9_driven_while_off](../../assets/schematics/bkf-9_driven_while_off.svg#only-light){ width="2708" }
![The test schematic bkf-9_driven_while_off](../../assets/schematics/bkf-9_driven_while_off-dark.svg#only-dark){ width="2708" }
</div>

```text
  warning    BKF-9 #nv0     J2 carries no supply, so the device on it has one of its own: while this board is off, a high level on J2.1 (Pin_1) and J2.2 (Pin_2) feeds +3V3 and +5V_USB through the clamp diodes of U5.3 (+) and the diodes of Q1, up to 4.3 mA a line (estimate)
                            part J2
                            related: net +3V3, net +5V_USB, part Q1, part U5, pin J2.1, pin J2.2, pin U5.3
                            supply behind J2 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            U5.3 diode = to +5V_USB (partdb builtin:ti/tlv900x.toml TLV900x)
                            Q1 diode = to +3V3 (derived the diode's direction in the schematic)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back
                            input in1:225cb5d0b5e04095
  warning    BKF-9 #3he     J8 carries a debug port without a reference voltage, so a probe cannot tell that this board is off: while this board is off, a high level on J8.2 (Pin_2) and J8.3 (Pin_3) feeds +3V3 through the clamp diodes of U15.4 (PA13/SWDIO) and U15.5 (PA14/SWCLK), with no resistor in the way (estimate)
                            part J8
                            related: net +3V3, part U15, pin J8.2, pin J8.3, pin U15.4, pin U15.5
                            supply behind J8 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            U15.5 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            U15.4 diode = to +3V3 (assumed a CMOS pin has a clamp diode to its supply)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: a contact on the supply of the debug pins (VTref), so that the probe's outputs follow it
                            input in1:e56d3c3c260cd4d9
```

### `bkf-9_passive_element`

<div class="berc-sheet" markdown>
![The test schematic bkf-9_passive_element](../../assets/schematics/bkf-9_passive_element.svg#only-light){ width="2896" }
![The test schematic bkf-9_passive_element](../../assets/schematics/bkf-9_passive_element-dark.svg#only-dark){ width="2896" }
</div>

```text
  error      BKF-9 #1eg     the device on J3 has a supply of its own: while this board is off, a high level on J3.1 (Pin_1) feeds +3V3 through the diodes of D5, with no resistor in the way
                            part J3
                            related: net +3V3, part D5, pin J3.1
                            supply behind J3 = its own (project bkf-9_passive_element.berc.toml connectors.J3.own_supply)
                            D5 diode = to +3V3 (derived the diode's direction in the schematic)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back
                            input in1:b68fbdbcca3db0dd
  warning    BKF-9 #fc2     J2 carries no supply, so the device on it has one of its own: while this board is off, a high level on J2.1 (Pin_1) and J2.2 (Pin_2) feeds +3V3 through the diodes of D3 and D4, with no resistor in the way (estimate)
                            part J2
                            related: net +3V3, part D3, part D4, pin J2.1, pin J2.2
                            supply behind J2 = its own (assumed a device on a connector without a supply contact has a supply of its own)
                            D3 diode = to +3V3 (derived the diode's direction in the schematic)
                            D4 diode = to +3V3 (derived the diode's direction in the schematic)
                            off_current_max = 100 µA (derived BKF-9 default)
                            fix: inputs that stand a voltage without supply (Ioff), larger series resistors, or pull-up switches of two transistors back to back
                            input in1:8d5cb3c27bddc769
```

BKF-9 also fires on the test schematics of other checks: `ana-13_separate_adc`, `conn-5_flat_cable`, `conn-9_two_way_on_logic`, `dbg-28_shared_debug_lines`, `drv-16_bootstrap_diodes`, `drv-19_gate_resistor`, `drv-24_braking_energy`, `hs-13_source_side`, `io-10_internal_pulls`, `io-9_fought_outputs`, `lay-28_pair_lengths`, `lib-7_hidden_reset_function`, `ser-4_lvds_termination`.

<!-- berc:generated-end -->
