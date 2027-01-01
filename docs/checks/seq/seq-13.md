# `SEQ-13` Supplies of one part at levels that do not go together

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The relations between two supplies of a part in the [part data](../../part-database.md) (`supply_relation`: one has to equal the other, or must not be below it), and the voltages of the rails that the pins are on.

**What it catches.** Two rails that break such a relation while both are up, although each is inside its own range. The finding comes only when no voltage inside the two ranges keeps the relation.

**What it leaves out.** Two pins on one rail, also behind a ferrite bead, a fuse or an inductor. A rail whose voltage is not known. Two rails that must be equal and differ by less than the `within` of the part data, or by less than `equal_within` where the datasheet gives no figure. What happens while the rails rise belongs to [`SEQ-7`](seq-7.md).

**Why it matters.** Inside the part, diodes and level shifters join the supply domains. With the wrong one on top a current flows from the higher supply into the lower one, and the part draws too much, latches up or reads its inputs wrongly. A check of each pin against its own range sees nothing.

**Example.** An EFM32 Series 1 controller: VREGVDD and AVDD have to be equal and the highest voltage of the system. IOVDD on 3.3 V with AVDD on 2.5 V is wrong. On a SAM E70, VDDIN and VDDIO must have the same level.

**How to check.** Read the notes below the table of operating conditions: the relations stand there more often than in the table. Compare the rails of each pair.

**Fix.** Both pins on one rail. Where a pin needs another voltage, choose the rails so that the highest supply of the datasheet is the highest on the board.

**References.** Silicon Labs AN0002.1, EFM32 and EFR32 Wireless Gecko Series 1 hardware design considerations, section 2.3; Microchip SAM E70/S70/V70/V71 data sheet DS60001527, section 7.2.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-13"]`, or for one run with `--set SEQ-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-13.equal_within` | 0.1 V | how far two supplies that have to be equal may differ where the datasheet gives no figure |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-13` reports on it.

### `seq-13_supply_levels`

<div class="berc-sheet" markdown>
![The test schematic seq-13_supply_levels](../../assets/schematics/seq-13_supply_levels.svg#only-light){ width="2625" }
![The test schematic seq-13_supply_levels](../../assets/schematics/seq-13_supply_levels-dark.svg#only-dark){ width="2625" }
</div>

```text
  error      SEQ-13 #59k    VDDIN (+3V3) has to be equal to VDDIO (+1V8) on U3, and they are at 3.3 V and 1.8 V
                            net +1V8, net +3V3, part U3
                            related: pin U3.1, pin U3.2
                            relation of the supplies = has to be equal to (datasheet DS60001527 section 7.2 p. 41, section 7.2.1 p. 41, they rise together)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            fix: both pins on one rail, or rails whose levels keep what the datasheet asks
                            input in1:8382a8f95a990f59
  error      SEQ-13 #rmk    VREGVDD and AVDD (+2V5) must not be below IOVDD0 (+3V3) on U1, and they are at 2.5 V and 3.3 V
                            net +2V5, net +3V3, part U1
                            related: pin U1.1, pin U1.2, pin U1.4
                            relation of the supplies = must not be below (datasheet AN00021 section 2.3 p. 3, the highest voltage in the system)
                            +2V5 voltage = 2.5 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: both pins on one rail, or rails whose levels keep what the datasheet asks
                            input in1:ac772a48c8ad92c4
```

SEQ-13 also fires on the test schematics of other checks: `seq-7_rise_together`.

<!-- berc:generated-end -->
