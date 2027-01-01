# `PAS-43` Passive that no maker offers in its case size

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-24, CFG-5 |

**Missing:** a rated voltage that no part of the case has, a resistance that a case does not come in, the saturation current of an inductor in its case, tantalum and film capacitors.

**Data it needs:** graph, part classes, values. **Folds in:** [`BOM-2`](../bom/bom-2.md), [`BOM-12`](../bom/bom-12.md).

<!-- berc:facts-end -->

**Looks at.** The value, the rated voltage, the dielectric and the rated power of each resistor, ceramic capacitor and inductor in a chip case that has no order code yet.

**What it catches.** A combination that cannot be bought: too much capacitance for the case at the rated voltage, too much inductance, or a power rating that no resistor of that size has.

**Why it matters.** The schematic and the layout are finished before anybody looks for the part. If the part does not exist, the footprint has to grow, and the layout around it changes.

**Example.** A 24 V input has two capacitors drawn as 100 µF, 50 V, X7R in 0402. The largest 50 V X7R capacitor in 0402 in the catalogues has 470 nF. A 100 µF part needs an electrolytic capacitor.

**How to check.** Compare each part with the largest value in the makers' catalogues for the same case. The check has these tables:

| Parts | Compared | Read from |
|---|---|---|
| Ceramic capacitors | the largest capacitance at the rated voltage or above, for class 1, for 125 °C class 2 (X7R, X7S, X7T) and for any ceramic | the part numbers of the Murata GRM and TDK C catalogues, and the high-voltage tables of KEMET |
| Inductors | the largest inductance | Murata LQ, Taiyo Yuden LB, LBMF and LK, TDK MLG |
| Resistors | the highest rated power, for shunts up to 0.5 Ω and for others | Vishay CRCW-HP and WSLF, Yageo PA, Susumu KRL, ROHM LTR, KOA RK73B |

What a small case holds, a larger one can hold too. A capacitor without a rated voltage is compared with the largest capacitance at any voltage, and a resistor without a power rating is not compared.

A part is a warning when it asks for more than 10 times (`far`) the largest value there is. Below that it is a candidate, because another maker may be ahead of these catalogues: a capacitor or inductor from 3 times on, a resistor from 1 time on. A capacitor rated above the highest voltage that the tables have for its case is not judged: a series for higher voltages may exist. A part with an order code is left to [`BOM-12`](../bom/bom-12.md). A capacitor that is polarized, or whose technology is known to be no ceramic one, is not judged.

**Fix.** A larger case, a lower rating, several parts in parallel, or another technology. If the part does exist, give its order code.

**References.** Murata, *Chip Multilayer Ceramic Capacitors for General Purpose*, C02E. TDK, *Multilayer Ceramic Chip Capacitors, C series, commercial grade*. KEMET, *High Voltage with Flexible Termination System*, C0G and X7R, tables 1A and 1B. Vishay, *CRCW-HP e3*, document 20043.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-43"]`, or for one run with `--set PAS-43.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-43.far` | 10 | how many times the most that the catalogues have in a case is beyond doubt: below it a part is a candidate |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-43` reports on it.

### `pas-43_parts_that_cannot_exist`

<div class="berc-sheet" markdown>
![The test schematic pas-43_parts_that_cannot_exist](../../assets/schematics/pas-43_parts_that_cannot_exist.svg#only-light){ width="2360" }
![The test schematic pas-43_parts_that_cannot_exist](../../assets/schematics/pas-43_parts_that_cannot_exist-dark.svg#only-dark){ width="2360" }
</div>

```text
  warning    PAS-43 #qq9    C1 and C2 (100 µF at 50 V, X7R) are in case size 0402: the catalogues read for this check end at a capacitance of 470 nF there, and this is 212.8 times as much
                            part C1, part C2
                            highest capacitance in 0402 = 470 nF (datasheet Murata GRM catalogue C02E (2020), TDK C series catalogue (31 Aug 2026), KEMET high voltage C0G and X7R (C1025 in CC101, 7 Jul 2016, tables 1A and 1B))
                            rated voltage = 50 V (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            dielectric = X7R (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            technology = mlcc (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:a0dcb3e998c0572f
  warning    PAS-43 #84c    C3 (10 µF, C0G) is in case size 0603: the catalogues read for this check end at a capacitance of 33 nF there, and this is 303.0 times as much
                            part C3
                            highest capacitance in 0603 = 33 nF (datasheet Murata GRM catalogue C02E (2020), TDK C series catalogue (31 Aug 2026), KEMET high voltage C0G and X7R (C1025 in CC101, 7 Jul 2016, tables 1A and 1B))
                            dielectric = C0G (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            technology = mlcc (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:ed3ba874c9a19838
  warning    PAS-43 #4y4    L1 (1 mH) is in case size 0402: the catalogues read for this check end at a inductance of 2.2 µH there, and this is 454.5 times as much
                            part L1
                            highest inductance in 0402 = 2.2 µH (datasheet Murata chip coil catalogue O05E-20, Taiyo Yuden LB, LBMF and LK series (2019), TDK MLG series)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:e6301c6085e3c787
  warning    PAS-43 #p2g    R1 (5 W) is in case size 0402: the catalogues read for this check end at a power rating of 330 mW there, and this is 15.2 times as much
                            part R1
                            highest power rating in 0402 = 330 mW (datasheet Vishay CRCW-HP e3 (20043), WSLF (30193), Yageo PA (V.11), Susumu KRL, ROHM LTR, KOA RK73B)
                            rated power = 5 W (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:baf1ab780e3266d1
  warning    PAS-43 #5y5    C4 (4.7 µF at 50 V, X7R) is in case size 0603: the catalogues read for this check end at a capacitance of 1 µF there, and this is 4.7 times as much
                            part C4
                            highest capacitance in 0603 = 1 µF (datasheet Murata GRM catalogue C02E (2020), TDK C series catalogue (31 Aug 2026), KEMET high voltage C0G and X7R (C1025 in CC101, 7 Jul 2016, tables 1A and 1B))
                            rated voltage = 50 V (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            dielectric = X7R (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            technology = mlcc (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:dac81f4a041f8f51
  warning    PAS-43 #jbz    R2 (500 mW) is in case size 0402: the catalogues read for this check end at a power rating of 330 mW there, and this is 1.5 times as much
                            part R2
                            highest power rating in 0402 = 330 mW (datasheet Vishay CRCW-HP e3 (20043), WSLF (30193), Yageo PA (V.11), Susumu KRL, ROHM LTR, KOA RK73B)
                            rated power = 500 mW (sch pas-43_parts_that_cannot_exist.kicad_sch)
                            fix: a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one
                            input in1:8e22866ac60cec9a
```

PAS-43 also fires on the test schematics of other checks: `bom-2_second_ratings`.

<!-- berc:generated-end -->
