# `DEC-11` Parallel ceramic capacitors a decade apart

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6, NET-5 |

**Data it needs:** graph, part classes, rails, values, pin roles.

<!-- berc:facts-end -->

**Looks at.** Capacitor values per rail.

**What it catches.** Capacitors in parallel on one rail whose values are a decade or more apart (10 µF with 10 nF, 100 nF with 1 nF), without values in between.

**Why it matters.** Each capacitor is a series RLC; between the self-resonances of a large and a small one, the large one is already inductive and the small one still capacitive, and the two form a parallel resonance with an impedance *peak* higher than either part alone. Modern MLCCs in the same package have nearly the same ESL, so a 10 nF next to a 100 nF adds little at high frequency and creates a peak; the "decade ladder" comes from through-hole days.

**Example.** `+1V2_CORE` on an FPGA with 10 µF, 100 nF and 1 nF, all 0402: anti-resonance peaks around tens of MHz where the core current has energy; three 100 nF and one 10 µF give a flatter impedance.

**How to check.** Parse the values (`IMP-6`), sort per rail, flag gaps of ≥ 10× between neighbours; a suggestion only. The rails with a gap between the same two values are one finding. The net of a supply a chip makes itself, with no other source on it, is left out: the chip's datasheet states the capacitors.

**Fix.** Several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails, a PDN impedance target and a simulation.

**References.** Ott chapter 11 (multiple decoupling capacitors and anti-resonance); MT-101 "Real capacitors and their parasitics", "Types of decoupling capacitors".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-11"]`, or for one run with `--set DEC-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-11.max_ratio` | 10 | neighbouring capacitor values on a rail this many times apart or more are a gap |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-11` reports on it.

### `dec-11_decade_apart`

<div class="berc-sheet" markdown>
![The test schematic dec-11_decade_apart](../../assets/schematics/dec-11_decade_apart.svg#only-light){ width="2709" }
![The test schematic dec-11_decade_apart](../../assets/schematics/dec-11_decade_apart-dark.svg#only-dark){ width="2709" }
</div>

```text
  suggestion DEC-11 #764    +1V2_CORE: 1 nF (C1) next to 100 nF (C2), 100× apart with no value in between: an anti-resonance peak
                            net +1V2_CORE, part C1, part C2
                            max_ratio = 10 (derived DEC-11 default)
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
  suggestion DEC-11 #8y4    +1V2_CORE: 100 nF (C2) next to 10 µF (C3), 100× apart with no value in between: an anti-resonance peak
                            net +1V2_CORE, part C2, part C3
                            max_ratio = 10 (derived DEC-11 default)
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
```

### `dec-11_external_vcc`

<div class="berc-sheet" markdown>
![The test schematic dec-11_external_vcc](../../assets/schematics/dec-11_external_vcc.svg#only-light){ width="1714" }
![The test schematic dec-11_external_vcc](../../assets/schematics/dec-11_external_vcc-dark.svg#only-dark){ width="1714" }
</div>

```text
  suggestion DEC-11 #vna    +5V: 10 nF (C1) next to 10 µF (C2), 1000× apart with no value in between: an anti-resonance peak
                            net +5V, part C1, part C2
                            max_ratio = 10 (derived DEC-11 default)
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
```

### `dec-11_one_habit`

<div class="berc-sheet" markdown>
![The test schematic dec-11_one_habit](../../assets/schematics/dec-11_one_habit.svg#only-light){ width="1735" }
![The test schematic dec-11_one_habit](../../assets/schematics/dec-11_one_habit-dark.svg#only-dark){ width="1735" }
</div>

```text
  suggestion DEC-11 #stb    2 rails have 10 nF next to 10 µF, 1000× apart with no value in between: an anti-resonance peak on +1V0, +1V2
                            net +1V0, net +1V2, part C1, part C2, part C3, part C4
                            max_ratio = 10 (derived DEC-11 default)
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
  suggestion DEC-11 #zdj    +1V8: 470 pF (C7) next to 1 µF (C8), 2128× apart with no value in between: an anti-resonance peak
                            net +1V8, part C7, part C8
                            max_ratio = 10 (derived DEC-11 default)
                            fix: several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation
```

DEC-11 also fires on the test schematics of other checks: `bom-19_odd_one_out`, `clk-22_spread_spectrum`, `dec-2_too_little_on_a_rail`, `dec-7_regulator_caps`, `draw-15_distant_decoupling`, `hs-17_esd_array_supply`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_same_address_on_linked_board`, `lay-31_hot_loops`, `pas-11_class_3_capacitors`, `pas-17_stiff_capacitors`, `pas-35_undamped_beads`, `short-5_fixture_short`, `usb-5_device_bulk`.

<!-- berc:generated-end -->
