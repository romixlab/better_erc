# `LEAK-6` Pull-up on a line held low in sleep

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-7 |

**Missing:** pulls that the firmware turns on in an MCU.

**Data it needs:** graph, part classes, values, rails, rail voltages, project file: nets.sleep.

<!-- berc:facts-end -->

**Looks at.** The nets whose level in sleep the project file states, and the resistors that pull them to a rail or ground, on the board or inside a part.

**What it catches.** A pull-up on a line that some part holds low in a low-power state (or a pull-down on a line held high): the resistor carries V / R for the whole sleep.

**Why it matters.** Pull resistors are sized for the active state and forgotten for sleep. A 10 kΩ pull-up on an enable that the MCU holds low while asleep is 330 µA, ten times the sleep current of the MCU itself.

**Example.** A sensor's open-drain interrupt output with a 10 kΩ pull-up to 3.3 V, where the sensor asserts the interrupt (low) until read, and the MCU sleeps before reading it: 330 µA through the night. The internal pull-up of the MCU (~40 kΩ) or a 100 kΩ external one would do at that speed.

**How to check.** State the level that a line rests at while the product sleeps, as `sleep` of the net under `[nets]` in the project file:

```toml
[nets."/SENSOR_INT"]
sleep = "low"
```

The check takes each resistor that pulls such a net to the opposite level and computes the current that it carries. A current above `max_current`, 50 µA by default, is reported. A net without `sleep` is not judged, and the check does not run on a project that states none. A resistor inside a part at an enable, reset or sleep input counts too, with the resistance that the [part database](../../part-database.md) gives. The pulls that firmware turns on in an MCU are not known to the check.

The budget is `max_current` when the project file sets it. Otherwise it follows the supply that `[intent]` states: 5 µA with `leakage = "very_low"`, and 500 µA for a board that no battery or solar cell supplies.

**Fix.** Raise the value, pull the other way, or change the firmware so the line rests at the pull's level.

**References.** AN4899 §5.1.3 "GPIO current consumption", §7.4 "Configure GPIO when entering low-power modes".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LEAK-6"]`, or for one run with `--set LEAK-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LEAK-6.max_current` | 0.00005 A | the current one pull resistor may carry while the product sleeps |

## Facts about the board

What `[intent]` in the [project file](../../project-file.md#say-what-kind-of-board-it-is) states changes this check. A severity or a value set for the check under `[checks]` wins.

| Fact | Effect | Reason |
|---|---|---|
| `leakage`, else `power` | `max_current` with `very_low`: 0.000005 A; power from `mains`, `usb` or `external` only: 0.0005 A, and what lies between that and the default is one severity lower | how much a board may lose at rest depends on what supplies it |

Why this hides no damage: nothing on the board is stressed: the energy is what is lost.

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-6` reports on it.

### `leak-6_inner_pulls`

<div class="berc-sheet" markdown>
![The test schematic leak-6_inner_pulls](../../assets/schematics/leak-6_inner_pulls.svg#only-light){ width="1193" }
![The test schematic leak-6_inner_pulls](../../assets/schematics/leak-6_inner_pulls-dark.svg#only-dark){ width="1193" }
</div>

```text
  suggestion LEAK-6 #a16    /DRV_ON is held high in sleep, and the pull-down inside U2.1 (nSLEEP) (500 kΩ) carries 6.6 µA all that time
                            net /DRV_ON, pin U2.1
                            related: net +3V3, part U2
                            level of /DRV_ON in sleep = high (project leak-6_inner_pulls.berc.toml nets."/DRV_ON".sleep)
                            pull-down of U2.1 = 500 kΩ (partdb builtin:ti/drv8833.toml DRV8833)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            max_current = 5 µA (project leak-6_inner_pulls.berc.toml intent.leakage)
                            fix: firmware that leaves the line at the level of the pull, or a supply of the part that is off in sleep
                            input in1:6e01757a901b4711
```

### `leak-6_pulls_in_sleep`

<div class="berc-sheet" markdown>
![The test schematic leak-6_pulls_in_sleep](../../assets/schematics/leak-6_pulls_in_sleep.svg#only-light){ width="2018" }
![The test schematic leak-6_pulls_in_sleep](../../assets/schematics/leak-6_pulls_in_sleep-dark.svg#only-dark){ width="2018" }
</div>

```text
  suggestion LEAK-6 #vnk    /EN_B is held high in sleep, and the pull-down R5 (10 kΩ) carries 330 µA all that time
                            net /EN_B, part R5
                            related: net +3V3, net GND
                            level of /EN_B in sleep = high (project leak-6_pulls_in_sleep.berc.toml nets."/EN_B".sleep)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            max_current = 50 µA (derived LEAK-6 default)
                            fix: a higher resistance, a pull up instead, or firmware that leaves the line at the level of its pull
                            input in1:34446b874ca2ed3e
  suggestion LEAK-6 #nyx    /INT_A is held low in sleep, and the pull-up R1 (10 kΩ) carries 330 µA all that time
                            net /INT_A, part R1
                            related: net +3V3
                            level of /INT_A in sleep = low (project leak-6_pulls_in_sleep.berc.toml nets."/INT_A".sleep)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            max_current = 50 µA (derived LEAK-6 default)
                            fix: a higher resistance, a pull down instead, or firmware that leaves the line at the level of its pull
                            input in1:34446b874ca2ed3e
```

<!-- berc:generated-end -->
