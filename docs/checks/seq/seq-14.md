# `SEQ-14` Supply ramp outside what the part allows

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-8, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The slowest and fastest rise of a supply in the [part data](../../part-database.md) (`supply_ramp`), and how fast the converter or load switch of the rail raises it: the soft-start time (`soft_start_time`), the capacitor at a soft-start pin (`source_current`, `ramp_end`), or the rise time of a load switch with the capacitor that slows it (`output_ramp`).

**What it catches.** A rail that rises faster than the part allows, or slower. The average from zero to the full voltage counts, and a tolerance of the soft start counts in favour of the board.

**What it leaves out.** A rail whose source has no such data, and one made by several converters. A load switch that is on for good: its rail rises with the supply in front of it. A soft-start pin with anything but capacitors to ground on it, such as a tracking divider. Steps and plateaus within a ramp, and the effect of the load.

**Why it matters.** A fast edge triggers the clamp against electrostatic discharge inside the part, which then shorts the supply for a moment. A slow one leaves the power-on reset without a valid start: the part runs before its supply is good, and fails at some power-ups only.

**Example.** An AM625 allows 18 V/ms at its supplies. A load switch TPS22918 with its CT pin open raises 1.8 V at more than that; 1 nF at CT keeps it well below.

**How to check.** Divide the rail voltage by the soft-start time. For a load switch take the rise time of its datasheet at the capacitor fitted, which covers 10 % to 90 % of the voltage. Compare with the supply slew rate in the operating conditions of each part on the rail.

**Fix.** Too fast: a larger soft-start capacitor, or a load switch with a controlled edge. Too slow: a smaller capacitor, or the external supervisor that the datasheet of the part asks for with a slow supply.

**References.** TI AM62x hardware design considerations, SPRAD21, section 6.1.1.1.3; TI TPS22918 datasheet, SLVSD76 (rise time against CT); Microchip DS70005439, section 7.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-14` reports on it.

### `seq-14_supply_ramps`

<div class="berc-sheet" markdown>
![The test schematic seq-14_supply_ramps](../../assets/schematics/seq-14_supply_ramps.svg#only-light){ width="2710" }
![The test schematic seq-14_supply_ramps](../../assets/schematics/seq-14_supply_ramps-dark.svg#only-dark){ width="2710" }
</div>

```text
  warning    SEQ-14 #vtn    VDDSHV0 (+1V8_A) rises at 26.7 V/ms behind U2, and U1 allows at most 18.0 V/ms
                            net +1V8_A, part U1
                            related: part U2, pin U1.1
                            U1 supply ramp = at most 18.0 V/ms (datasheet SPRSP58D section 6.12.2.1 p. 103)
                            U2 output ramp = 26.7 V/ms, typical (datasheet SLVSD76C equation 3 p. 14, 10 % to 90 %; table 2 gives 29 µs/V at 3.3 V with nothing at CT)
                            fix: a longer soft start, a capacitor that slows the load switch, or a switch with a slower edge
                            input in1:20eaaa19e7009d82
  warning    SEQ-14 #eak    VDDIO (+3V3_C) rises at only 0.713 V/ms behind U5 with C2, and U6 allows at least 1.900 V/ms
                            net +3V3_C, part U6
                            related: part C2, part U5, pin U6.2
                            U6 supply ramp = at least 1.900 V/ms (datasheet DS60001527 table 58-3 p. 1902)
                            U5 output ramp = in 4.63 ms to 5.43 ms (datasheet SLVSAG7F table 7.5 p. 5)
                            fix: a shorter soft start: a smaller capacitor at the soft-start pin
                            input in1:14ffc45e4a829111
```

<!-- berc:generated-end -->
