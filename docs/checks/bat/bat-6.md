# `BAT-6` Regulator on a battery without undervoltage lockout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Regulators on the net of a lithium battery without protection (`BAT-1`), their undervoltage lockout (`uvlo` in the [part data](../../part-database.md)), and what holds their enable.

**What it catches.** A regulator or boost converter fed from a lithium battery that runs on below the voltage at which the cell must stop discharging: its own undervoltage lockout is lower, no divider on its enable stops it earlier, and no protector cuts the cell off.

Also a converter on a battery of any type that turns off and on again in a loop: the battery sags under the load, the lockout turns the converter off, the battery recovers by more than the hysteresis, and the converter starts again.

**What it leaves out.** A battery with a protector on the board or stated as protected, a pack on a connector unless the project says `BAT-1.pack = "bare"`, and a battery of no stated type. LiFePO4 cells, whose cut-off is lower. A regulator without `uvlo` in its part data. An enable that an MCU, a supervisor or any other part holds. A regulator behind a switch, a transistor or a diode. For cells in series the cut-off of one cell is used, so a threshold that is too low for the whole pack may pass.

**Why it matters.** A boost converter keeps running as the cell falls, drawing more and more current to hold its output, until the cell is at its own internal limit. A lithium cell taken below its cut-off (about 2.5-3.0 V per cell) loses capacity and can become unsafe to recharge; an unprotected cell stored with such a load reaches 0 V. A restart loop near the end of the charge interrupts flash writes again and again, and can corrupt the flash. Even with a pack protector, the protector's cut-off is the last line, not a run limit.

**Example.** A boost from one Li-ion cell to 5 V whose own UVLO is around 1.8 V (fine for two alkaline cells, the part's other use): on a raw cell it runs the cell down to 1.8 V. A divider on EN setting a 3.2 V start and a 3.0 V stop keeps the cell inside its range.

**How to check.** Take the regulators whose power input is on the battery's net. Compare the highest falling lockout threshold with `cutoff`. When it is lower, look at the enable: tied or pulled up to the battery it never stops the regulator; with a divider to ground, the regulator is sure to be on while the divided voltage is above the enable's `vih`, and that battery voltage is compared with `cutoff` too.

For the restart loop the [project file](../../project-file.md) states three facts of the battery's net: its `voltage` as a range, its `current` and its `source_resistance` (the cell with its contacts and protector). Without the load the input rises by the current times the resistance. Compare that with the hysteresis at the input: `uvlo_hysteresis` in the part data, or `enable_hysteresis` times the ratio of a divider on the enable. The battery must get down to the turn-off voltage: its lowest voltage less the sag is at or below it. Nothing is reported when one of these figures is missing, or when two converters share the input. A pack on a connector counts as a battery with `kind = "battery"` on its net.

The default of `cutoff` is a chosen value, not a datasheet figure: a cell that must stop earlier needs its own.

**Fix.** An EN-pin divider with hysteresis, a supervisor or a load switch with UVLO, or a protector whose over-discharge threshold is set at the run limit.

**References.** SLVA769A §1 (UVLO in battery-powered applications), §3 (hysteresis); BQ297xx §4 (over-discharge thresholds of 2.0 V to 2.8 V), §8.4.3 (over-discharge status); TPS61023 datasheet (SLVSF14B) §7.3.1 (runs from an input down to 0.5 V once started); `PIN-16` for sagging inputs in general; Memfault Interrupt, "Schematic review checklist" (a cell that recovers after the cutoff).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-6"]`, or for one run with `--set BAT-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-6.cutoff` | 2.5 V | the voltage at which a lithium-ion or lithium-polymer cell must stop discharging |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-6` reports on it.

### `bat-6_low_lockout`

<div class="berc-sheet" markdown>
![The test schematic bat-6_low_lockout](../../assets/schematics/bat-6_low_lockout.svg#only-light){ width="2817" }
![The test schematic bat-6_low_lockout](../../assets/schematics/bat-6_low_lockout-dark.svg#only-dark){ width="2817" }
</div>

```text
  warning    BAT-6 #mjq     U1 runs until its input falls to 500 mV: nothing else ends the discharge of BT1 on /CELL1, a lithium battery that must stop at 2.5 V
                            net /CELL1, part U1
                            related: part BT1
                            U1 undervoltage lockout = 500 mV (datasheet SLVSF14B table 6.5 p. 5, VIN falling)
                            cutoff = 2.5 V (derived BAT-6 default)
                            fix: a divider with hysteresis on the enable or a supervisor that stops the regulator above the cell's cut-off, or a cell protector
                            input in1:fd67b9263e830342
  warning    BAT-6 #167     U2 runs until its input falls to 500 mV: nothing else ends the discharge of BT1 on /CELL1, a lithium battery that must stop at 2.5 V
                            net /CELL1, part U2
                            related: part BT1
                            U2 undervoltage lockout = 500 mV (datasheet SLVSF14B table 6.5 p. 5, VIN falling)
                            cutoff = 2.5 V (derived BAT-6 default)
                            fix: a divider with hysteresis on the enable or a supervisor that stops the regulator above the cell's cut-off, or a cell protector
                            input in1:fd67b9263e830342
  warning    BAT-6 #h5rf    U3 stays on down to 2.4 V by the divider R8 and R9 on its enable: nothing else ends the discharge of BT1 on /CELL1, a lithium battery that must stop at 2.5 V
                            net /CELL1, part U3
                            related: part BT1, part R8, part R9
                            U3 enable threshold = 1.2 V (partdb builtin:ti/tps61023.toml TPS61023)
                            battery voltage at the threshold = 2.4 V (derived the threshold over the ratio of the divider on the enable)
                            U3 undervoltage lockout = 500 mV (datasheet SLVSF14B table 6.5 p. 5, VIN falling)
                            cutoff = 2.5 V (derived BAT-6 default)
                            fix: a divider with hysteresis on the enable or a supervisor that stops the regulator above the cell's cut-off, or a cell protector
                            input in1:54c2b8b5404c3c89
```

### `bat-6_restart_loop`

```text
  warning    BAT-6 #q0w     U1 turns off by its undervoltage lockout when +BATT_A falls to about 2.8 V, and on again 200 mV above: without its load +BATT_A rises by 300 mV, so U1 starts, sags and stops in a loop (estimate)
                            net +BATT_A, part U1
                            +BATT_A source resistance = 150 mΩ (project bat-6_restart_loop.berc.toml nets."+BATT_A".source_resistance)
                            U1 hysteresis = 200 mV (datasheet SLVSAG7F table 7.5 p. 5)
                            current of U1 = all of the stated current (assumed the one converter on an input takes the current stated for it)
                            +BATT_A current = 2 A (project bat-6_restart_loop.berc.toml nets."+BATT_A".current)
                            fix: more hysteresis than the sag, by a divider with a resistor from the output or by a supervisor, or a lockout that stays off until the source is charged or replaced; less resistance in the source
                            input in1:7caa3d6a9cc002c4
  warning    BAT-6 #c7f     U4 turns off by its undervoltage lockout when +BATT_D falls to about 2.8 V, and on again 200 mV above: without its load +BATT_D rises by 300 mV, so U4 starts, sags and stops in a loop (estimate)
                            net +BATT_D, part U4
                            +BATT_D source resistance = 150 mΩ (project bat-6_restart_loop.berc.toml nets."+BATT_D".source_resistance)
                            U4 hysteresis = 200 mV (datasheet SLVSAG7F table 7.5 p. 5)
                            current of U4 = all of the stated current (assumed the one converter on an input takes the current stated for it)
                            +BATT_D current = 2 A (project bat-6_restart_loop.berc.toml nets."+BATT_D".current)
                            fix: more hysteresis than the sag, by a divider with a resistor from the output or by a supervisor, or a lockout that stays off until the source is charged or replaced; less resistance in the source
                            input in1:f96f9c0fa3bcef1e
```

<!-- berc:generated-end -->
