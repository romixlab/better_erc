# `RAIL-27` Power selector without a default state

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Jumpers whose symbol does not say that a position is closed, and headers of three pins, where they bring power to a net with loads that no other source reaches.

**What it catches.** There are two cases:

- a rail whose only source is an open jumper, or several open jumpers to choose from. A jumper with three pads counts as open when its symbol bridges neither side.
- a header of three pins with a source at both ends and the loads at the middle pin, without a shunt in the BOM.

**What it leaves out.** A selector that says which position is fitted: a symbol such as `SolderJumper_3_Bridged12`, a field with `1-2`, `2-3`, `default` or `closed`, or for a header any part in the BOM that is called a shunt or jumper and has no connected pin. A rail that another source reaches, such as a 0 Ω resistor beside the jumper. A two-pin jumper whose symbol says neither open nor closed. A header of two pins, which may be a connector for a switch. A header that has no source at one of its ends, or whose middle pin is at a voltage that neither end has: it is a connector. Text on the sheet is not read.

**Why it matters.** The assembler builds what the BOM and the footprints say. A selector with no position fitted gives a board without a supply, and somebody has to find out at the bench which side was meant. With the wrong one the board runs from a supply it was not tested with.

**Example.** A header of three pins selects USB or the battery as `VIN`. The header is in the BOM and the shunt is not: every board arrives dead.

**How to check.** Follow each rail back to its source with all jumpers open and all headers empty. A rail that loses its supply needs a stated default.

**Fix.** A jumper symbol and footprint bridged at the default position, a shunt in the BOM with its position in a field of the header, or a 0 Ω resistor at each position with one left out.

**References.** KiCad library `Jumper`: symbols `SolderJumper_3_Open`, `SolderJumper_3_Bridged12`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-27"]`, or for one run with `--set RAIL-27.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-27.max_feed` | 100 Ω | the largest series resistor that still feeds a rail (an RC filter, a shunt) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-27` reports on it.

### `rail-27_power_selectors`

<div class="berc-sheet" markdown>
![The test schematic rail-27_power_selectors](../../assets/schematics/rail-27_power_selectors.svg#only-light){ width="2766" }
![The test schematic rail-27_power_selectors](../../assets/schematics/rail-27_power_selectors-dark.svg#only-dark){ width="2766" }
</div>

```text
  warning    RAIL-27 #sr8   +VIN_A, which supplies U2, gets its power only through J3 from +5V and +5V_USB, and nothing says which position is fitted: a board as built may have no supply there
                            net +VIN_A
                            related: net +5V, net +5V_USB, part J3, part U2
                            fix: a jumper symbol bridged at the default position, a shunt for the header in the BOM, or a 0 Ω resistor fitted at one position and left out at the other
                            input in1:9f77bd19e45e8522
  warning    RAIL-27 #ggv   +VIN_B, which supplies U4, gets its power only through JP1 and JP2 from +5V and +5V_USB, and none of its positions is drawn closed: a board as built may have no supply there
                            net +VIN_B
                            related: net +5V, net +5V_USB, part JP1, part JP2, part U4
                            fix: a jumper symbol bridged at the default position, a shunt for the header in the BOM, or a 0 Ω resistor fitted at one position and left out at the other
                            input in1:9f77bd19e45e8522
  warning    RAIL-27 #jxk   +VIN_C, which supplies U5, gets its power only through JP3 from +5V and +5V_USB, and none of its positions is drawn closed: a board as built may have no supply there
                            net +VIN_C
                            related: net +5V, net +5V_USB, part JP3, part U5
                            fix: a jumper symbol bridged at the default position, a shunt for the header in the BOM, or a 0 Ω resistor fitted at one position and left out at the other
                            input in1:9f77bd19e45e8522
```

<!-- berc:generated-end -->
