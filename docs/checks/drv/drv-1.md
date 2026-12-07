# `DRV-1` MOSFET gate threshold vs driving level

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-5 |

<!-- berc:facts-end -->

**Looks at.** VGS(th) of the FET (part data), the drive voltage.

**What it catches.** A MOSFET whose gate is driven by a level that does not reach well above its threshold voltage VGS(th) (maximum value, over temperature), so the FET may not turn on at all.

**Why it matters.** VGS(th) is the voltage where the FET just starts to conduct (a drain current of 250 µA or 1 mA in most datasheets), not where it is fully on. A 3.3 V GPIO on a FET with VGS(th) up to 4 V leaves some parts off and others half-on: the sample on the bench works, the production lot does not, and a half-on FET in a load path heats until it fails.

**Example.** An IRF540N (VGS(th) 2-4 V) switching a 12 V fan directly from a 3.3 V MCU pin: it works on one board and not on the next. An AO3400 class part, specified at 2.5 V, does the same job from 3.3 V.

**How to check.** For each FET, the high level of the gate net (the driving pin's VOH, `NET-7`, or the rail the gate is pulled to, `NET-5`) against VGS(th) max from the part data, with margin; `DRV-20` then checks RDS(on).

**Fix.** A logic-level FET specified at the available drive, or a gate driver or level shifter.

**References.** AN11158 §2.6.1 "Static characteristics" (Table 5, Fig. 6 VGS(th) over temperature, Fig. 7 subthreshold current); SLVA716 §2.3 "Vth Voltage Disadvantage"; AoE3 chapter 3.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
