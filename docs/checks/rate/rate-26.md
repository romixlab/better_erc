# `RATE-26` Electrolytic capacitor lifetime at the board's temperature below the product's life

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on CFG-2, CFG-5, CFG-7, RPT-3, RPT-26 |

**Missing:** the rated life of more series, the heat of ripple in capacitors outside converters.

**Data it needs:** graph, part classes, values, passive technology, project file: intent.ambient, project file: intent.life_years.

<!-- berc:facts-end -->

**Looks at.** The rated life and temperature of each aluminium electrolytic capacitor, its ripple current, and the ambient temperature and product life that the project file states.

**What it catches.** Wet aluminium, polymer and hybrid electrolytic capacitors whose expected life at their core temperature (the board's ambient plus ripple self-heating) is shorter than the life the board's intent states.

**Why it matters.** Electrolytics wear out: the electrolyte dries through the seal, capacitance falls and ESR rises (CDE: it doubles by the end of life). Wet aluminium life doubles for every 10 K below the rated temperature and halves for every 10 K above (Nichicon, Würth SN008); polymer and OS-CON life grows tenfold per 20 K (Vishay 90017). A hybrid capacitor also holds a liquid electrolyte, so its life follows the rule of a wet one, ripple heat included (Nippon Chemi-Con). A 2000 h at 105 °C part at a 75 °C core lasts about 16000 h, under two years of continuous operation.

**Example.** A 24/7 industrial controller rated for 10 years at 60 °C ambient with 85 °C 1000 h electrolytics on its 24 V input.

**How to check.** State both in the project file:

```toml
[intent]
ambient = { min = -20, max = 60 }
life_years = 10
```

The check starts from the rated life `L0` at the rated temperature `T0`, which are `lifetime` and `temperature_max` in the part data. The life at the core temperature `T` is `L0 × 2^((T0 − T)/10)` for a wet or hybrid capacitor and `L0 × 10^((T0 − T)/20)` for a polymer one. No life counts as more than `max_years`, 15 by default, as the makers ask.

The core is at the highest ambient temperature, plus the heat of the ripple current for a wet or hybrid capacitor. That heat is `ripple_rise`, 5 K by default, at the rated ripple current, and it grows with the square of the current. For hybrid series Nippon Chemi-Con states 5 K to 20 K, so set `ripple_rise` for a series that is hotter. `RATE-25` describes how the ripple current is found; it needs the load of the converter as `current` under `[nets]`. Here it is the current at the nominal input voltage of a step-down converter, and at the lowest one of a step-up converter, not at the worst point of the range: the wear adds up over years. Where the ripple current is not known, only the ambient temperature counts, and the true life is shorter than the computed one.

The maker's formula for hybrid capacitors counts the rated life with the rated ripple current already flowing. The check leaves this credit out, because not every data sheet states it. The computed life is therefore the shorter one, as long as `ripple_rise` is the figure of the series. With the default of 5 K and a hotter series it can be too long when the ripple current is above the rated one, which `RATE-25` reports. In cases of 6.3 mm and less the life grows by 1.7 for each 10 K, not by 2; the check does not know the case.

The product counts as powered all the time at its highest ambient temperature. For one that is on for part of the day, set `hours_per_year`: 2920 for eight hours a day. A capacitor without a rated life in the part data is not judged.

**Fix.** A higher temperature or long-life series, a polymer or hybrid capacitor, ceramics, or less ripple and heat.

**References.** Keys of the [PAS page](../pas/index.md) reference list: NIC-AL; CDE-AL; VIS-OSCON; WE-SN008 (Würth Elektronik SN008, *Expected Lifetime of Aluminum Electrolytic and Aluminum Polymer Capacitor*, [we-online.com](https://www.we-online.com/components/media/o173043v410%20SN008a%20EN.pdf)); Nippon Chemi-Con CAT. No. E1001A, *Lifetime Estimation of Conductive Polymer Hybrid Aluminum Electrolytic Capacitors*, p. 1, equations 1 and 4 and tables 1 to 3 ([chemi-con.co.jp](https://www.chemi-con.co.jp/products/relatedfiles/capacitor/catalog/al-lifetimehybrid-e.pdf)); EAT-SC for supercapacitors.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-26"]`, or for one run with `--set RATE-26.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-26.ripple_rise` | 5 K | how much hotter its rated ripple current makes the core of a wet electrolytic (Nichicon CAT.8101C section 2-9-5) or a hybrid one (5 K to 20 K by the series, Nippon Chemi-Con CAT. No. E1001A, lifetime of hybrid capacitors, p. 1, table 3) |
| `RATE-26.hours_per_year` | 8766 h | how long the product is on in a year; the default is all the time |
| `RATE-26.max_years` | 15 years | the longest life that the makers let the formula give, whatever the temperature (Vishay 90017) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-26` reports on it.

### `rate-26_electrolytic_life`

<div class="berc-sheet" markdown>
![The test schematic rate-26_electrolytic_life](../../assets/schematics/rate-26_electrolytic_life.svg#only-light){ width="2039" }
![The test schematic rate-26_electrolytic_life](../../assets/schematics/rate-26_electrolytic_life-dark.svg#only-dark){ width="2039" }
</div>

```text
  warning    RATE-26 #5e9   C1 UWT1E101MCL1GS lasts about 7.3 years at a core temperature of 45 °C (1000 h at 105 °C), less than the 10 years of the product (estimate)
                            part C1
                            product life = 10 years (project rate-26_electrolytic_life.berc.toml intent.life_years)
                            ambient = 45 °C (project rate-26_electrolytic_life.berc.toml intent.ambient)
                            hours_per_year = 8766 h (assumed RATE-26.hours_per_year)
                            C1 UWT1E101MCL1GS rated life = 1000 h at 105 °C (datasheet Nichicon data sheet: Aluminum electrolytic capacitors UWT, chip type, wide temperature range, 105 °C, p. 1)
                            fix: a series with a longer life or a higher temperature, a polymer or ceramic capacitor, or a cooler place and less ripple current
                            input in1:8f96507e10ef0f85
  warning    RATE-26 #z2z   C3 EEEFK1E331P lasts about 3.3 years at a core temperature of 66 °C (2000 h at 105 °C), less than the 10 years of the product (estimate)
                            part C3
                            product life = 10 years (project rate-26_electrolytic_life.berc.toml intent.life_years)
                            ambient = 45 °C (project rate-26_electrolytic_life.berc.toml intent.ambient)
                            hours_per_year = 8766 h (assumed RATE-26.hours_per_year)
                            ripple_rise = 5 K (assumed RATE-26.ripple_rise)
                            C3 EEEFK1E331P rated life = 2000 h at 105 °C (datasheet Panasonic data sheet: Aluminum electrolytic capacitors, surface mount type, FK series, p. 1)
                            C3 EEEFK1E331P rated ripple current = 600 mA, and it carries about 1.24 A (partdb builtin:panasonic/eee-fk.toml EEE-FK F 600 mA (2) ripple_current)
                            fix: a series with a longer life or a higher temperature, a polymer or ceramic capacitor, or a cooler place and less ripple current
                            input in1:c9fa7b4daeaf06e7
  warning    RATE-26 #nv5   C6 HYBRID-33U-25V lasts about 7.6 years at a core temperature of 54 °C (2000 h at 105 °C), less than the 10 years of the product (estimate)
                            part C6
                            product life = 10 years (project rate-26_electrolytic_life.berc.toml intent.life_years)
                            ambient = 45 °C (project rate-26_electrolytic_life.berc.toml intent.ambient)
                            hours_per_year = 8766 h (assumed RATE-26.hours_per_year)
                            ripple_rise = 5 K (assumed RATE-26.ripple_rise)
                            C6 HYBRID-33U-25V rated life = 2000 h at 105 °C (partdb parts.lock.toml HYBRID-33U-25V lifetime (manual))
                            C6 HYBRID-33U-25V rated ripple current = 900 mA, and it carries about 1.24 A (partdb parts.lock.toml HYBRID-33U-25V ripple_current (manual))
                            fix: a series with a longer life or a higher temperature, a polymer or ceramic capacitor, or a cooler place and less ripple current
                            input in1:2200e62af7566a90
```

<!-- berc:generated-end -->
