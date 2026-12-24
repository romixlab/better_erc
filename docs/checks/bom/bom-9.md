# `BOM-9` Part without a value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** The value field.

**What it catches.** A component whose value field is empty.

**Why it matters.** An empty value gives an empty BOM line: the assembler cannot buy it, and a reviewer cannot check it. With resistors and capacitors it also blinds every value-based check (`I2C-9`, `RAIL-2`).

**Example.** A capacitor placed from a generic `C` symbol, footprint set, value never typed.

**How to check.** A component (not a power symbol) whose Value field is empty in the variant checked (`erc_checks/src/bom/bom_9.rs`); `DNP` and `DNM` as values are accepted. A symbol excluded from the BOM (`in_bom no`, such as a `VHRD_Graphic:DOC_LINK` documentation link with value `~`) is not a part to buy and is skipped; a fitted or DNP part still in the BOM is not. A part with an order code can be bought, so it is no error: a warning for a resistor, capacitor or inductor, whose value other checks need, and a suggestion for the rest, one finding per order code. A placeholder as the order code (`TBD`) does not count.

**Fix.** Fill in the value (and the MPN, `BOM-14`).

**References.** Test schematics `bom-10_values` (R2) and `bom-9_graphic_symbols` (V1 skipped, R1), `bom-9_order_codes`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-9` reports on it.

### `bom-9_graphic_symbols`

<div class="berc-sheet" markdown>
![The test schematic bom-9_graphic_symbols](../../assets/schematics/bom-9_graphic_symbols.svg#only-light){ width="569" }
![The test schematic bom-9_graphic_symbols](../../assets/schematics/bom-9_graphic_symbols-dark.svg#only-dark){ width="569" }
</div>

```text
  error      BOM-9 #n54     R1 has no value
                            part R1
                            fix: fill in the value (and the MPN)
```

### `bom-9_order_codes`

<div class="berc-sheet" markdown>
![The test schematic bom-9_order_codes](../../assets/schematics/bom-9_order_codes.svg#only-light){ width="904" }
![The test schematic bom-9_order_codes](../../assets/schematics/bom-9_order_codes-dark.svg#only-dark){ width="904" }
</div>

```text
  error      BOM-9 #w27     Q3 has no value
                            part Q3
                            fix: fill in the value (and the MPN)
  error      BOM-9 #11j     Q5 has no value
                            part Q5
                            fix: fill in the value (and the MPN)
  warning    BOM-9 #eqs     R1 has no value: only the order code RC0402FR-0710KL says what is fitted
                            part R1
                            fix: fill in the value; for a part without one, its type (the order code)
  suggestion BOM-9 #2g7     Q1 and Q2 have no value: only the order code CSD23382F4 says what is fitted
                            part Q1, part Q2
                            fix: fill in the value; for a part without one, its type (the order code)
```

BOM-9 also fires on the test schematics of other checks: `bom-10_values`, `drv-5_no_values`.

<!-- berc:generated-end -->
