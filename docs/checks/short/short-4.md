# `SHORT-4` Power to ground through low-value resistors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5, IMP-6 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The power structure, resistor values.

**What it catches.** A resistor or a chain of resistors from a rail to a ground whose total resistance draws more current than a set limit or burns more than its rating.

**Why it matters.** A 0 Ω link from `+3V3` to `GND` is a dead short; a 10 Ω "load" is 330 mA and 1 W in an 0603 rated for 0.1 W. Most come from a pull-down placed on the wrong side of a label, a value typo (10 instead of 10k), or a 0 Ω that tied a rail to ground in a variant.

**Example.** A divider for an ADC drawn as 100k / 10k, entered as `100k` and `10` (the `k` lost): 33 mA through the lower resistor, still a working rail, and the ADC reads 0.

**How to check.** Sum the resistance along chains from each rail to each ground (`NET-2`, `IMP-6`); report currents above a project threshold and dissipation above a resistor's rating. The rating is the lowest one of its order codes, its `Power` field or its value (`1/4W`). Without any, the check assumes what a usual thick-film resistor of the case size takes (0.125 W in an 0603 up to 1 kΩ and 0.1 W above, 0.25 W in a 1206) and marks the finding as an estimate. In a chain, the power is judged only where nothing else carries current between its resistors. The power of a resistor that [RATE-2](../rate/rate-2.md) reports by the parts snapshot is left to that check.

**Fix.** Correct the value or the wiring; if a real load is meant, size it.

**References.** KOA RK73B datasheet p. 2 (power rating by case size); Catalogue `RATE-2` (resistor power rating); FEATURES `IMP-6` (value parsing).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SHORT-4"]`, or for one run with `--set SHORT-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SHORT-4.max_current` | 0.05 A | the current a resistor path from a rail to ground may draw |
| `SHORT-4.max_chain` | 3 | the most resistors in series followed from a rail to a ground |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-4` reports on it.

### `short-4_low_resistance`

<div class="berc-sheet" markdown>
![The test schematic short-4_low_resistance](../../assets/schematics/short-4_low_resistance.svg#only-light){ width="2391" }
![The test schematic short-4_low_resistance](../../assets/schematics/short-4_low_resistance-dark.svg#only-dark){ width="2391" }
</div>

```text
  error      SHORT-4 #ns4   +3V3 to GND through R1 (0 Ω): a dead short
                            net +3V3, net GND, part R1
                            path resistance = 0 Ω (derived the Value fields along the path, in series)
                            rail voltage = 3.3 V (derived voltage from the net name)
                            max_current = 50 mA (derived SHORT-4 default)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
  error      SHORT-4 #zhj   +5V to GND through R3, R4 (20 Ω): 250 mA from 5 V
                            net +5V, net GND, part R3, part R4
                            path resistance = 20 Ω (derived the Value fields along the path, in series)
                            rail voltage = 5 V (derived voltage from the net name)
                            max_current = 50 mA (derived SHORT-4 default)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
```

### `short-4_power_rating`

<div class="berc-sheet" markdown>
![The test schematic short-4_power_rating](../../assets/schematics/short-4_power_rating.svg#only-light){ width="1569" }
![The test schematic short-4_power_rating](../../assets/schematics/short-4_power_rating-dark.svg#only-dark){ width="1569" }
</div>

```text
  error      SHORT-4 #hfe   +24V to GND through R15, R16 (2 kΩ): 12 mA from 24 V; R15 dissipates 144 mW and is rated for 125 mW; R16 dissipates 144 mW and is rated for 125 mW (estimate)
                            net +24V, net GND, part R15, part R16
                            path resistance = 2 kΩ (derived the Value fields along the path, in series)
                            rail voltage = 24 V (derived voltage from the net name)
                            R15 rated power = 125 mW (assumed a usual thick-film resistor in 0603: KOA RK73B, applications and ratings p. 2)
                            R16 rated power = 125 mW (assumed a usual thick-film resistor in 0603: KOA RK73B, applications and ratings p. 2)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
  error      SHORT-4 #bj2   +24V to GND through R8 (1 kΩ): 24 mA from 24 V; R8 dissipates 576 mW and is rated for 125 mW (estimate)
                            net +24V, net GND, part R8
                            path resistance = 1 kΩ (derived the Value fields along the path, in series)
                            rail voltage = 24 V (derived voltage from the net name)
                            R8 rated power = 125 mW (assumed a usual thick-film resistor in 0603: KOA RK73B, applications and ratings p. 2)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
  error      SHORT-4 #ed0   +24V to GND through R9 (2 kΩ): 12 mA from 24 V; R9 dissipates 288 mW and is rated for 250 mW
                            net +24V, net GND, part R9
                            path resistance = 2 kΩ (derived the Value fields along the path, in series)
                            rail voltage = 24 V (derived voltage from the net name)
                            R9 rated power = 250 mW (sch short-4_power_rating.kicad_sch)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
```

### `short-4_rating_by_value`

<div class="berc-sheet" markdown>
![The test schematic short-4_rating_by_value](../../assets/schematics/short-4_rating_by_value.svg#only-light){ width="1439" }
![The test schematic short-4_rating_by_value](../../assets/schematics/short-4_rating_by_value-dark.svg#only-dark){ width="1439" }
</div>

```text
  error      SHORT-4 #5dd   +12V to GND through R1 (1.2 kΩ): 10 mA from 12 V; R1 dissipates 120 mW and is rated for 100 mW (estimate)
                            net +12V, net GND, part R1
                            path resistance = 1.2 kΩ (derived the Value fields along the path, in series)
                            rail voltage = 12 V (derived voltage from the net name)
                            R1 rated power = 100 mW (assumed a usual thick-film resistor in 0603: KOA RK73B, applications and ratings p. 2)
                            fix: correct the value (10 for 10k?) or the wiring; size a real load for its current and power
```

SHORT-4 also fires on the test schematics of other checks: `ana-14_common_mode`, `ana-8_input_beyond_supply`, `rate-22_zener_power`, `rate-2_supply_shunts`.

<!-- berc:generated-end -->
