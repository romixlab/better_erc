# `BOM-17` One MPN with two different values (a copy-paste part)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, values, part classes.

<!-- berc:facts-end -->

**Looks at.** MPN and value fields.

**What it catches.** The same MPN on parts with different values: a 10 kΩ MPN on a part whose value says 4.7 kΩ.

**Why it matters.** A copied part keeps its MPN when only the value is edited. The BOM groups by MPN, so the 4.7 kΩ silently becomes 10 kΩ on the board, while the schematic still reads 4.7 kΩ. It is the cheapest form of `BOM-12` to catch: no MPN decoding needed.

**Example.** A pull-up block copied from an I2C bus to a reset line, value changed from 4k7 to 100k, MPN `RC0402FR-074K7L` left as it was: the reset line gets 4.7 kΩ.

**How to check.** Group parts by MPN; more than one distinct value (after normalising notation, `IMP-6`) is a finding. better_erc (`erc_checks/src/bom/bom_17.rs`) groups the parts, DNP ones too (another variant may fit them), by every MPN field they carry, and compares the values read in their class's unit (`4k7` and `4.7k` are one value; a value that does not read compares as text). The value of a resistor, capacitor or inductor that is a name (`RID_BOM`), and any KiCad expression, stands against no other: the order codes are the value there. The value of a connector, test point, switch, jumper or mounting hole says what it is for (`SWD`, `Display`) and is not compared. The name of another part is: a regulator `LDO_1V8` with the MPN of `LDO_3V3` is a finding. Values that have the MPN as a word agree (`TVS58CA` and `main: TVS58CA; low: TVS36CA`, a part with an order code per variant). When an edited part has several MPNs that stand against the same values, that is one finding.

**Fix.** Correct the MPN on the edited parts.

**References.** Yageo RC_L "Ordering information - global part number"; catalogue `BOM-12`. Test schematics `bom-17_mpn_values` and `bom-17_order_codes`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-17` reports on it.

### `bom-17_mpn_values`

<div class="berc-sheet" markdown>
![The test schematic bom-17_mpn_values](../../assets/schematics/bom-17_mpn_values.svg#only-light){ width="743" }
![The test schematic bom-17_mpn_values](../../assets/schematics/bom-17_mpn_values-dark.svg#only-dark){ width="743" }
</div>

```text
  error      BOM-17 #rs6    MPN RC0402FR-074K7L carries 2 different values: 4k7 on R1, R2; 100k on R3
                            part R1, part R2, part R3
                            R1 Value = 4k7 (sch bom-17_mpn_values.kicad_sch)
                            R2 Value = 4.7k (sch bom-17_mpn_values.kicad_sch)
                            R3 Value = 100k (sch bom-17_mpn_values.kicad_sch)
                            fix: correct the MPN on the parts whose value was edited
```

### `bom-17_order_codes`

<div class="berc-sheet" markdown>
![The test schematic bom-17_order_codes](../../assets/schematics/bom-17_order_codes.svg#only-light){ width="1593" }
![The test schematic bom-17_order_codes](../../assets/schematics/bom-17_order_codes-dark.svg#only-dark){ width="1593" }
</div>

```text
  error      BOM-17 #vtj    MPNs C1608X5R0G476M080AC, CL10A476MQ8NZNE and GRM188R60G476ME15D carry 2 different values: 47u on C1, C2; 100u on C3
                            part C1, part C2, part C3
                            C1 Value = 47u (sch bom-17_order_codes.kicad_sch)
                            C2 Value = 47u (sch bom-17_order_codes.kicad_sch)
                            C3 Value = 100u (sch bom-17_order_codes.kicad_sch)
                            fix: correct the MPN on the parts whose value was edited
  error      BOM-17 #e6d    MPN TVS12A carries 2 different values: TVS12A on D4; TVS24A on D5
                            part D4, part D5
                            D4 Value = TVS12A (sch bom-17_order_codes.kicad_sch)
                            D5 Value = TVS24A (sch bom-17_order_codes.kicad_sch)
                            fix: correct the MPN on the parts whose value was edited
  error      BOM-17 #q0g    MPN LDO33TEST carries 2 different values: LDO_1V8 on U2; LDO_3V3 on U1
                            part U1, part U2
                            U2 Value = LDO_1V8 (sch bom-17_order_codes.kicad_sch)
                            U1 Value = LDO_3V3 (sch bom-17_order_codes.kicad_sch)
                            fix: correct the MPN on the parts whose value was edited
```

BOM-17 also fires on the test schematics of other checks: `bom-23_order_codes_differ`, `bom-9_order_codes`, `pas-21_unrated_safety_capacitors`, `pas-30_ferrite_saturation`, `pas-34_beads_as_inductors`.

<!-- berc:generated-end -->
