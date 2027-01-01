# `DRV-14` Inductive load switched without a freewheel path

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (CFG-2 for loads behind connectors |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Inductive loads (part class, project data for connectors).

**What it catches.** A solenoid, motor, coil, valve or transformer switched by a transistor with no freewheel diode, TVS or snubber across the load or the switch. The relay case is `DRV-9`.

**Why it matters.** Same physics as the relay: interrupting an inductor's current makes the voltage rise until something conducts. Motors and solenoids store far more energy than a relay coil, so the switch fails faster, and the spike couples into everything sharing its ground.

**Example.** A 12 V solenoid valve on a connector, switched by a low-side NMOS with no diode: the FET avalanches at every turn-off; it survives only if its avalanche energy rating covers the solenoid's stored energy.

**How to check.** Switches whose load is an inductive part (by class) or a connector declared as inductive in the project; look for a diode, TVS or RC across the load or the switch. Between the two MOSFETs of a half-bridge no diode is needed, because their body diodes carry the current. Only a switch on a pin that carries the load current counts. A pin typed as a logic pin (input, output, bidirectional, tri-state, open collector or emitter) or named like a control pin (`PWM`, `Tacho`, `TACH`, `FG`, `RPM`, `SENSE`, `CTRL`) carries none. For example, a BSS138 that pulls a 4-pin fan's `PWM` input low switches a signal, while the P-MOSFET on the fan's `+` pin switches the motor and needs the diode.

**Fix.** A freewheel diode (fast or Schottky) across the load, or a TVS across the switch where a fast decay is needed.

**References.** Wikipedia, Flyback diode "Operation", "Applications"; AN11158 §2.4 (avalanche ratings); catalogue `DRV-9`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-14` reports on it.

### `drv-14_fan_connector`

<div class="berc-sheet" markdown>
![The test schematic drv-14_fan_connector](../../assets/schematics/drv-14_fan_connector.svg#only-light){ width="2220" }
![The test schematic drv-14_fan_connector](../../assets/schematics/drv-14_fan_connector-dark.svg#only-dark){ width="2220" }
</div>

```text
  warning    DRV-14 #64d    the inductive load on connector J1 is switched on /FAN1_LOW by Q1 with no freewheel diode, TVS or snubber: interrupting its current drives the switch into avalanche
                            net /FAN1_LOW, part J1
                            related: part Q1
                            fix: a freewheel diode (fast or Schottky) across the load, or a TVS across the switch where a fast decay is needed
```

### `drv-14_fan_header`

<div class="berc-sheet" markdown>
![The test schematic drv-14_fan_header](../../assets/schematics/drv-14_fan_header.svg#only-light){ width="752" }
![The test schematic drv-14_fan_header](../../assets/schematics/drv-14_fan_header-dark.svg#only-dark){ width="752" }
</div>

```text
  warning    DRV-14 #694    motor M1 is switched on /PUMP_SW by Q3 with no freewheel diode, TVS or snubber: interrupting its current drives the switch into avalanche
                            net /PUMP_SW, part M1
                            related: part Q3
                            fix: a freewheel diode (fast or Schottky) across the load, or a TVS across the switch where a fast decay is needed
```

### `drv-14_inductive_loads`

<div class="berc-sheet" markdown>
![The test schematic drv-14_inductive_loads](../../assets/schematics/drv-14_inductive_loads.svg#only-light){ width="2498" }
![The test schematic drv-14_inductive_loads](../../assets/schematics/drv-14_inductive_loads-dark.svg#only-dark){ width="2498" }
</div>

```text
  warning    DRV-14 #tht    solenoid SOL1 is switched on /VALVE_SW by Q1 with no freewheel diode, TVS or snubber: interrupting its current drives the switch into avalanche
                            net /VALVE_SW, part SOL1
                            related: part Q1
                            fix: a freewheel diode (fast or Schottky) across the load, or a TVS across the switch where a fast decay is needed
```

DRV-14 also fires on the test schematics of other checks: `rate-5_shared_and_switched`.

<!-- berc:generated-end -->
