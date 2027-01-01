# `RATE-6` Regulator current above its rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on RPT-2, CFG-2, CFG-5 |

**Missing:** the sum of the loads at the board's input. Few parts have a supply current in the part data yet.

**Data it needs:** graph, part classes, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The current the project states for the output rail of a linear or switching regulator, else the supply currents of the parts on it, and the regulator's rated output current. The last two come from the [part database](../../part-database.md).

**What it catches.** A regulator whose output rail draws more than its rated output current, when the loads' consumption is known.

**Why it matters.** Beyond its rating the regulator current-limits: the rail sags, parts brown out at the worst moment (radio transmit bursts, LED flashes, motor start). Even below the limit, current sets dissipation (`RATE-21`). Consumption grows during a design as features are added to an "auxiliary" rail.

**Example.** A TLV702 (300 mA) feeding an ESP32 module: Wi-Fi transmit peaks reach several hundred milliamps, so the rail dips and the module resets during transmission, although the average consumption is well below 300 mA.

**How to check.** The load is the largest `current` stated under `[nets.NET]` for the regulator's output or a net behind beads and small resistors on the same rail; state the peak, not the average. It must not exceed the rated output current. A rail with a second supply is left out, because the two may share the load.

Without a stated current the check adds up the `supply_current` of the parts on the rail: the typical value, or the highest one where the datasheet gives no typical one. A linear regulator or load switch on the rail adds the current stated for its own output, or the sum of the parts there. A switching converter on the rail adds the power of its own output divided by the highest voltage of the rail, without its losses. All parts count as running at the same time, so the finding is an estimate; a stated current replaces it.

The sum leaves out what it cannot know: a part without this figure, a part that also runs from a supply the regulator does not feed, what the outputs of a part drive, and a switching converter whose own load is not known. The real load is higher by these, so a rail that passes is not proven right.

**Fix.** A regulator with a higher rating (or a buck converter), splitting the loads over two rails, or bulk capacitance sized for short peaks.

**References.** TLV702 datasheet (300 mA rating); SLVA118 §3 (power dissipation in the linear regulator).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-6` reports on it.

### `rate-6_regulator_current`

<div class="berc-sheet" markdown>
![The test schematic rate-6_regulator_current](../../assets/schematics/rate-6_regulator_current.svg#only-light){ width="2859" }
![The test schematic rate-6_regulator_current](../../assets/schematics/rate-6_regulator_current-dark.svg#only-dark){ width="2859" }
</div>

```text
  warning    RATE-6 #are    U1 (TLV70233DBVR) is rated for 300 mA at its output +3V3_A and feeds the 450 mA of +3V3_A: beyond its rating it limits the current and the rail sags
                            net +3V3_A, part U1
                            U1 rated output current = 300 mA (datasheet SLVSAG6D table 6.3 p. 4)
                            +3V3_A current = 450 mA (project rate-6_regulator_current.berc.toml nets."+3V3_A".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:20b5f73c2d3b9fb9
  warning    RATE-6 #ym2    U3 (AP2112K-3.3TRG1) is rated for 600 mA at its output +3V3_C and feeds the 800 mA of +3V3_CF: beyond its rating it limits the current and the rail sags
                            net +3V3_C, part U3
                            related: net +3V3_CF
                            U3 rated output current = 600 mA (datasheet DS39724 electrical characteristics p. 4 to 8)
                            +3V3_CF current = 800 mA (project rate-6_regulator_current.berc.toml nets."+3V3_CF".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:58d5820936bc2c13
```

### `rate-6_summed_loads`

<div class="berc-sheet" markdown>
![The test schematic rate-6_summed_loads](../../assets/schematics/rate-6_summed_loads.svg#only-light){ width="2238" }
![The test schematic rate-6_summed_loads](../../assets/schematics/rate-6_summed_loads-dark.svg#only-dark){ width="2238" }
</div>

```text
  warning    RATE-6 #3pf    U1 (TLV70233DBVR) is rated for 300 mA at its output +3V3_A and feeds U11, U12 and U13, whose supply currents add up to 435 mA: beyond its rating it limits the current and the rail sags (estimate)
                            net +3V3_A, part U1
                            related: part U11, part U12, part U13
                            U1 rated output current = 300 mA (datasheet SLVSAG6D table 6.3 p. 4)
                            loads at the same time = 435 mA (assumed all parts on the rail run at the same time)
                            U11 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U12 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U13 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:4ba84d69b164825b
  warning    RATE-6 #fne    U3 (AP2112K-3.3TRG1) is rated for 600 mA at its output +3V3_C and feeds U4, U16, U17 and U18, whose supply currents and the 250 mA of +1V8 behind U4 add up to 685 mA: beyond its rating it limits the current and the rail sags (estimate)
                            net +3V3_C, part U3
                            related: net +1V8, part U4, part U16, part U17, part U18
                            U3 rated output current = 600 mA (datasheet DS39724 electrical characteristics p. 4 to 8)
                            loads at the same time = 685 mA (assumed all parts on the rail run at the same time)
                            U4 supply current = 35 µA (datasheet SLVSAG6D table 6.5 p. 5, no load)
                            U16 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U17 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U18 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            +1V8 current = 250 mA (project rate-6_summed_loads.berc.toml nets."+1V8".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:5dc59db54e99f8fb
```

### `rate-6_switching_converters`

<div class="berc-sheet" markdown>
![The test schematic rate-6_switching_converters](../../assets/schematics/rate-6_switching_converters.svg#only-light){ width="2279" }
![The test schematic rate-6_switching_converters](../../assets/schematics/rate-6_switching_converters-dark.svg#only-dark){ width="2279" }
</div>

```text
  warning    RATE-6 #kcx    U2 (TLV70218DBVR) is rated for 300 mA at its output +1V8_A and feeds the 700 mA of +1V8_A: beyond its rating it limits the current and the rail sags
                            net +1V8_A, part U2
                            U2 rated output current = 300 mA (datasheet SLVSAG6D table 6.3 p. 4)
                            +1V8_A current = 700 mA (project rate-6_switching_converters.berc.toml nets."+1V8_A".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:15a6635d3d809123
  warning    RATE-6 #qs8    U1 (RT5760A) is rated for 1 A at its output +3V3_A and feeds U2, U11, U12 and U13, whose supply currents and the 700 mA of +1V8_A behind U2 add up to 1.14 A: beyond its rating it limits the current and the rail sags (estimate)
                            net +3V3_A, part U1
                            related: net +1V8_A, part U2, part U11, part U12, part U13
                            U1 rated output current = 1 A (datasheet DS5760-04 p. 1)
                            loads at the same time = 1.14 A (assumed all parts on the rail run at the same time)
                            U2 supply current = 35 µA (datasheet SLVSAG6D table 6.5 p. 5, no load)
                            U11 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U12 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            U13 supply current = 145 mA (datasheet DS00001692E table 6-4 p. 41, high-speed host, four ports in use, industrial grade)
                            +1V8_A current = 700 mA (project rate-6_switching_converters.berc.toml nets."+1V8_A".current)
                            fix: a converter with a higher rated current, or the loads split over two rails
                            input in1:00f13835e4a83f60
  warning    RATE-6 #7y5    U3 (TLV70233DBVR) is rated for 300 mA at its output +3V3_B and feeds the 364 mA that U4 takes for +1V2_B: beyond its rating it limits the current and the rail sags (estimate)
                            net +3V3_B, part U3
                            related: net +1V2_B, part U4
                            U3 rated output current = 300 mA (datasheet SLVSAG6D table 6.3 p. 4)
                            loads at the same time = 364 mA (assumed all parts on the rail run at the same time)
                            U4 input current = 364 mA (derived 1 A at 1.2 V out of 3.3 V, without losses)
                            +1V2_B current = 1 A (project rate-6_switching_converters.berc.toml nets."+1V2_B".current)
                            fix: a regulator with a higher rated current, a switching regulator, or the loads split over two rails
                            input in1:07d8e30d79094f93
  warning    RATE-6 #pjt    U6 (RT5760A) is rated for 1 A at its output +3V3_D and feeds the 1.5 A of +3V3_D: beyond its rating it limits the current and the rail sags
                            net +3V3_D, part U6
                            U6 rated output current = 1 A (datasheet DS5760-04 p. 1)
                            +3V3_D current = 1.5 A (project rate-6_switching_converters.berc.toml nets."+3V3_D".current)
                            fix: a converter with a higher rated current, or the loads split over two rails
                            input in1:5d2a8b1c3ec8942d
```

RATE-6 also fires on the test schematics of other checks: `pas-39_thermal_ageing`.

<!-- berc:generated-end -->
