# `PAS-43` Passive that no maker offers in its case size

<!-- berc:facts (written by `just book`) -->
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
<!-- berc:generated-end -->
