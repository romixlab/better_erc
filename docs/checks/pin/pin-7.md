# `PIN-7` Fuse rating does not fit the expected current

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, RPT-2, CFG-2 |

**Missing:** fault current, the time-current curve, derating above 70 °C and of fuses without `fuse_rerating_70`.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The rated current of a one-time fuse, its temperature rerating in the [part data](../../part-database.md), the hottest ambient, and the current that the project file states for the net behind it. Also what the source of the fuse gives into a short: the limit of a load switch or the switch limit of a step-down converter.

**What it catches.** A fuse that does not sit between the two currents it has to tell apart: rated so low that the worst-case normal load (all loads on, hot, low input voltage, inrush) ages or blows it, or so high that the fault it is there for (a shorted output, a shorted cable) does not open it in time. The same goes for a source that limits its own current: a 3 A fuse behind a supply that gives 3 A never opens.

**Why it matters.** Fuses are derated: a fuse carries about 75 % of its rating indefinitely at 25 °C and less when hot. Above that it runs hot and fails early; far above the fault current it never opens and the cable becomes the fuse. The right value comes from two currents, both of which the designer has to know.

**Example.** A 1 A fuse ahead of a board that draws 0.8 A at the minimum input voltage has no margin (1 A × 0.75 = 0.75 A). This stays unnoticed when the fuse is chosen without both currents written down: the highest load it must carry and the lowest fault current it must break.

**How to check.** The rated current is the lowest one of the fuse's part numbers in the parts snapshot (`rated_current`), else the one in its value, such as `1A`. The stated current may be at most `max_load` (75 %) of it.

The project file has to state a current: `[nets."NAME"] current`. Without one the check does not run. It goes through the fuse when the fuse is the only way into the net's rail: no regulator on that side and no path around it. When the direction is not clear, nothing is reported.

`max_load` is for 25 °C. The `max` of `[intent] ambient` is the hottest ambient. Above 25 °C the fuse carries less by its rerating in the part data (`fuse_rerating_70`), on a straight line from 25 °C to 70 °C; between the two the finding is an estimate. Above 70 °C the figure for 70 °C counts and the finding says so, so a fuse that passes there may still be too small. For a fuse without that figure, set a lower `max_load` for a hot enclosure. The source of a fuse is judged when everything that feeds its rail has a known limit: a load switch with the formula of its limit resistor (`RAIL-6`), or a step-down converter with `switch_limit` in the part data, whose output current is never above that. The highest limits of the sources together must be at least `fault_min` (2) times the rated current. The Bel C1T chip fuse, for example, opens within 1 s to 120 s at twice its rated current; ECSS-Q-ST-30-11C asks for three times. Below that the finding is a suggestion, because the source itself protects the board then. The charge of the capacitors in front of the fuse is assumed not to open it. A connector, a battery and a linear regulator have no known limit, and the time-current curve is not read. Resettable fuses are in [`PIN-10`](pin-10.md).

**Fix.** Rating ≥ worst-case normal current / (0.75 × temperature rerating), and an opening time at the expected fault current short enough for the cable and connector (`PIN-11`).

**References.** Fuseology "Selection Factors" 1 (normal operating current, 25 % derating), 3 (ambient temperature), 4 and 5 (overload and maximum fault current); Littelfuse 466 and 468 datasheets, temperature re-rating curve (0.80 at 70 °C); Bel C1T datasheet, electrical characteristics (1 s to 120 s at 200 %); ECSS-Q-ST-30-11C Rev.2 6.17.3 c (a supply that delivers three times the fuse rating).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PIN-7"]`, or for one run with `--set PIN-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PIN-7.max_load` | 0.75 | the most of its rated current a one-time fuse may carry in normal operation at 25 °C, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-7` reports on it.

### `pin-7_fuse_load`

<div class="berc-sheet" markdown>
![The test schematic pin-7_fuse_load](../../assets/schematics/pin-7_fuse_load.svg#only-light){ width="2631" }
![The test schematic pin-7_fuse_load](../../assets/schematics/pin-7_fuse_load-dark.svg#only-dark){ width="2631" }
</div>

```text
  warning    PIN-7 #n35     Fuse F1 between +5V and +5V_A is rated 1 A and carries the 800 mA of +5V_A: a fuse carries 75 % of its rating for good, 750 mA here
                            net +5V, net +5V_A, part F1
                            +5V_A current = 800 mA (project pin-7_fuse_load.berc.toml nets."+5V_A".current)
                            F1 value = 1 A (sch pin-7_fuse_load.kicad_sch)
                            max_load = 0.75 (derived PIN-7 default)
                            fix: a fuse rated for at least 1.07 A, and more in a hot enclosure, that still opens at the lowest fault current
                            input in1:60a14b00899085ff
  warning    PIN-7 #hhq     Fuse F2 between +5V and +5V_B is rated 1 A and carries the 900 mA of +5V_B: a fuse carries 75 % of its rating for good, 750 mA here
                            net +5V, net +5V_B, part F2
                            +5V_B current = 900 mA (project pin-7_fuse_load.berc.toml nets."+5V_B".current)
                            FUSE-1A rated current = 1 A (partdb parts.lock.toml FUSE-1A rated_current (manual))
                            max_load = 0.75 (derived PIN-7 default)
                            fix: a fuse rated for at least 1.2 A, and more in a hot enclosure, that still opens at the lowest fault current
                            input in1:29659b2fedf0f454
```

### `pin-7_hot_fuses`

<div class="berc-sheet" markdown>
![The test schematic pin-7_hot_fuses](../../assets/schematics/pin-7_hot_fuses.svg#only-light){ width="1930" }
![The test schematic pin-7_hot_fuses](../../assets/schematics/pin-7_hot_fuses-dark.svg#only-dark){ width="1930" }
</div>

```text
  warning    PIN-7 #5f7     Fuse F1 between +5V and +5V_A is rated 1 A and carries the 650 mA of +5V_A: a fuse carries 75 % of its rating for good, 600 mA here at 70 °C
                            net +5V, net +5V_A, part F1
                            ambient = 70 °C (project pin-7_hot_fuses.berc.toml intent.ambient)
                            current at 70 °C against 25 °C = 80 % (datasheet LITTELFUSE-468 p. 2, temperature re-rating curve)
                            +5V_A current = 650 mA (project pin-7_hot_fuses.berc.toml nets."+5V_A".current)
                            F1 value = 1 A (sch pin-7_hot_fuses.kicad_sch)
                            max_load = 0.75 (derived PIN-7 default)
                            fix: a fuse rated for at least 1.08 A that still opens at the lowest fault current
                            input in1:dd8ec80eecc3b5f2
```

PIN-7 also fires on the test schematics of other checks: `pin-10_polyfuse_hold`, `rate-3_fault_current`.

<!-- berc:generated-end -->
