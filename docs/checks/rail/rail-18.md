# `RAIL-18` Two regulator outputs tied together

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** Power output pins on one net, parts that allow paralleling.

**What it catches.** Two regulator outputs (LDO, DC-DC, a module) on the same net without ORing, ballast or a part designed for paralleling.

**Why it matters.** Two regulators never agree on the voltage: the higher one carries all the load while the other's loop drives its output to zero current, or one sinks current from the other (a synchronous buck can sink), and current sharing is anyone's guess. Sometimes it is a leftover of two footprint options both populated.

**Example.** Two TLV70233 in parallel "for 600 mA": the one with the higher output takes nearly all the load and current-limits, the other idles. The LT3080 is built for paralleling: SET pins tied together and a few milliohms of trace as ballast to share the current.

**How to check.** Count power-output pins (regulator OUT/VOUT/SW-after-inductor) per rail (`NET-5`); more than one is a finding unless the part data marks the part as parallel-capable and ballast is present. The pin of a regulator's own internal supply (`VCC`, `INTVCC`) is no output on a rail of `internal_supply` or more: many regulators take an external 5 V there to run cooler. On a lower rail that another regulator drives, the pin feeds the whole rail, which is a finding; where the rail's voltage is not known it is a warning. Two such pins tied together with no other source on the net are a finding too.

**Fix.** One regulator of the needed current, a part made for paralleling with ballast, or ORing diodes / ideal-diode controllers when two sources are intended (`PIN-12`).

**References.** LT3080 "Paralleling Devices" (Figure 4, Table 1); KiCad ERC "Power pins and power flags" (why two power outputs on one net are already a pin conflict).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-18"]`, or for one run with `--set RAIL-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-18.internal_supply` | 4.5 V | a rail below this is under what a regulator's internal supply (VCC, INTVCC) makes, so the pin drives the rail |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-18` reports on it.

### `rail-18_bluepill_regulator`

<div class="berc-sheet" markdown>
![The test schematic rail-18_bluepill_regulator](../../assets/schematics/rail-18_bluepill_regulator.svg#only-light){ width="2216" }
![The test schematic rail-18_bluepill_regulator](../../assets/schematics/rail-18_bluepill_regulator-dark.svg#only-dark){ width="2216" }
</div>

```text
  error      RAIL-18 #8qb   the outputs of J3 and U1 all drive /3V3_EXT: parallel regulators fight, the higher one takes the load
                            net /3V3_EXT, part J3, part U1
                            fix: one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)
```

### `rail-18_external_vcc`

<div class="berc-sheet" markdown>
![The test schematic rail-18_external_vcc](../../assets/schematics/rail-18_external_vcc.svg#only-light){ width="1783" }
![The test schematic rail-18_external_vcc](../../assets/schematics/rail-18_external_vcc-dark.svg#only-dark){ width="1783" }
</div>

```text
  error      RAIL-18 #n9s   the outputs of U3 and U4 all drive +3V3: parallel regulators fight, the higher one takes the load
                            net +3V3, part U3, part U4
                            fix: one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)
```

### `rail-18_internal_supply_low`

<div class="berc-sheet" markdown>
![The test schematic rail-18_internal_supply_low](../../assets/schematics/rail-18_internal_supply_low.svg#only-light){ width="1714" }
![The test schematic rail-18_internal_supply_low](../../assets/schematics/rail-18_internal_supply_low-dark.svg#only-dark){ width="1714" }
</div>

```text
  error      RAIL-18 #w8t   the internal supply of U3 is on +3V3, which U2 drives: it is at 3.3 V, below what such a supply makes, so the pin feeds the whole rail
                            net +3V3, part U2, part U3
                            internal_supply = 4.5 (derived RAIL-18 default)
                            fix: only a capacitor on the pin, or an external supply in the range its datasheet allows
  error      RAIL-18 #3va   the internal supplies of U6 and U7 all drive /+VCC_TIED: each regulates it for its own chip, and they fight
                            net /+VCC_TIED, part U6, part U7
                            fix: a net and a capacitor of its own for each internal supply pin
  warning    RAIL-18 #c18   the internal supply of U5 is on /+VAUX, which U4 drives: its voltage is not known, and below the internal supply the pin feeds the whole rail
                            net /+VAUX, part U4, part U5
                            internal_supply = 4.5 (derived RAIL-18 default)
                            fix: only a capacitor on the pin, or an external supply in the range its datasheet allows
```

### `rail-18_module_schematic`

<div class="berc-sheet" markdown>
![The test schematic rail-18_module_schematic](../../assets/schematics/rail-18_module_schematic.svg#only-light){ width="1451" }
![The test schematic rail-18_module_schematic](../../assets/schematics/rail-18_module_schematic-dark.svg#only-dark){ width="1451" }
</div>

```text
  error      RAIL-18 #7jg   the outputs of U3 and sensor-board/U1 all drive /3V3_SENSOR = sensor-board/+3V3: parallel regulators fight, the higher one takes the load
                            net /3V3_SENSOR = sensor-board/+3V3, part U3, part sensor-board/U1
                            fix: one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)
```

### `rail-18_parallel_regulators`

<div class="berc-sheet" markdown>
![The test schematic rail-18_parallel_regulators](../../assets/schematics/rail-18_parallel_regulators.svg#only-light){ width="2492" }
![The test schematic rail-18_parallel_regulators](../../assets/schematics/rail-18_parallel_regulators-dark.svg#only-dark){ width="2492" }
</div>

```text
  error      RAIL-18 #vxe   the outputs of U3 and U4 all drive +1V8: parallel regulators fight, the higher one takes the load
                            net +1V8, part U3, part U4
                            fix: one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)
  error      RAIL-18 #m5g   the outputs of U1 and U2 all drive +3V3: parallel regulators fight, the higher one takes the load
                            net +3V3, part U1, part U2
                            fix: one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)
```

RAIL-18 also fires on the test schematics of other checks: `lib-16_pin_maps`, `lib-32_variant_pins`.

<!-- berc:generated-end -->
