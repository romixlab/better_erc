# `BOM-6` "Calculate later" part mounted

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6 |

**Data it needs:** graph, values. **Folds in:** [`BOM-5`](bom-5.md).

<!-- berc:facts-end -->

**Looks at.** Value field, DNP flag.

**What it catches.** A part with a placeholder value that is not DNP: it will be placed.

**Why it matters.** A placeholder on a DNP part is harmless (an option for later); on a mounted part the assembler must put something there. This is the version of `BOM-5` that breaks a build.

**Example.** A divider resistor `??` mounted in the base variant: the first article comes back with a 0 Ω, the rail it sets comes up at the regulator's reference voltage.

**How to check.** `BOM-5` findings filtered by the part's DNP flag (and its per-variant flags, `BOM-13`), one per text (`erc_checks/src/bom/bom_6.rs`). A part with an order code is a warning: the board is built with that part, and only the sheet still says that the value is open. A placeholder as the order code (`TBD`) does not count as one.

**Fix.** Decide the value, or make the part DNP.

**References.** FEATURES.md (`BOM-5`, `BOM-6`); KiCad variants (DNP per variant). Test schematics `bom-10_values` and `bom-6_open_values`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-6` reports on it.

### `bom-6_open_values`

<div class="berc-sheet" markdown>
![The test schematic bom-6_open_values](../../assets/schematics/bom-6_open_values.svg#only-light){ width="1064" }
![The test schematic bom-6_open_values](../../assets/schematics/bom-6_open_values-dark.svg#only-dark){ width="1064" }
</div>

```text
  error      BOM-6 #eh8     R3 and R7 are mounted with the placeholder value `0?` (also BOM-5)
                            part R3, part R7
                            Value = 0? (sch bom-6_open_values.kicad_sch)
                            fix: decide the value, or make the part DNP
  warning    BOM-6 #pbe     R1 and R2 are mounted with the placeholder value `0?`; the order code gets it built, the sheet still says that the value is open (also BOM-5)
                            part R1, part R2
                            Value = 0? (sch bom-6_open_values.kicad_sch)
                            fix: decide the value, or make the part DNP
```

BOM-6 also fires on the test schematics of other checks: `bom-10_values`.

<!-- berc:generated-end -->
