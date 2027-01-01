# `SEQ-11` Supervisor threshold wrong for its rail or load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Supervisors whose [part data](../../part-database.md) states `supervisor` and the figure `reset_threshold`, the rail each one watches (at its supply pin, or through a divider at its sense input), the voltage of that rail, and the lowest supply of the parts it resets.

**What it catches.** There are two findings:

- the reset comes while the rail is right: the highest threshold is above the lowest voltage of a regulated rail, or the lowest threshold is above all the rail ever reaches. This is an error.
- the reset comes too late: the rail may fall below the lowest supply of a part while the supervisor still says that all is well. This is a warning, and a suggestion when only the tolerance of the threshold lets it. The parts are those on the reset, and the memories on the same rail that share a signal with a controller on the reset.

**What it leaves out.** A supervisor without a threshold in the part data, or with a ground pin that is not on ground. A threshold inside the range of a rail that no regulator holds, such as a battery, where it is there on purpose. A part that another output on the same reset may hold in time, because its threshold is high enough or not known. A rail or a part whose limits are not known.

**Why it matters.** The variants of a supervisor differ by one letter in the part number. One letter too high, and the board resets at a load step, in the cold or never starts. One letter too low, and a flash memory is written below its lowest supply, which leaves damaged data that no later reset repairs.

**Example.** A supervisor with a threshold of 2.63 V on a 3.3 V rail, with a controller that works from 1.7 V and a flash memory that needs 2.7 V: during a slow power-down the controller goes on writing while the memory is already outside its range.

**How to check.** Read the threshold with its tolerance over temperature for the exact part number, and multiply it by the divider where there is one. It has to lie below the rail voltage less its tolerance, and above the lowest supply of every part that the reset protects.

**Fix.** The variant whose threshold lies between the two limits. Where none fits, a rail with a closer tolerance or a part that works at a lower supply.

**References.** TI TPS3839 datasheet, SBVS193, section 7.5 (thresholds of the variants); Analog Devices MAX809 datasheet, 19-0344 (reset threshold selection).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-11` reports on it.

### `seq-11_supervisor_threshold`

<div class="berc-sheet" markdown>
![The test schematic seq-11_supervisor_threshold](../../assets/schematics/seq-11_supervisor_threshold.svg#only-light){ width="2720" }
![The test schematic seq-11_supervisor_threshold](../../assets/schematics/seq-11_supervisor_threshold-dark.svg#only-dark){ width="2720" }
</div>

```text
  error      SEQ-11 #yvj    U2 (TPS3831K33DQNR) holds its reset until +2V5 is above 2.857 V, and +2V5 never gets above 2.5 V
                            net +2V5, part U2
                            U2 reset threshold = 2.857 V to 2.974 V (datasheet SBVS193D table 7.5 p. 7, -40 to 85 °C)
                            +2V5 voltage = 2.5 V (partdb builtin:ti/tlv702.toml TLV702)
                            fix: the variant with the next lower threshold, or a rail with a closer tolerance
                            input in1:13dd453ca17adb41
  error      SEQ-11 #35h    U5 (TPS3808G01DBVR) may reset at up to 3.367 V, and +3V3_B may be as low as 3.3 V while it is right
                            net +3V3_B, part U5
                            related: part R1, part R2
                            U5 reset threshold = 3.235 V to 3.367 V (datasheet SBVS050N table 4-1 p. 3, table 6.5 p. 6, ±2 %, -40 to 125 °C)
                            divider = 0.1227 (derived the values of R1 and R2)
                            +3V3_B voltage = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            fix: the variant with the next lower threshold, or a rail with a closer tolerance
                            input in1:186a6c2997760cbb
  warning    SEQ-11 #23e    U8 (TPS3831L30DQNR) lets +3V3_C fall to 2.564 V before it resets, and U10 needs 2.7 V
                            net +3V3_C, part U8
                            related: part U10
                            U8 reset threshold = 2.564 V to 2.669 V (datasheet SBVS193D table 7.5 p. 7, -40 to 85 °C)
                            U10 lowest supply = 2.7 V (partdb builtin:winbond/w25q128jv.toml W25Q128JV)
                            fix: the variant whose lowest threshold is above what every part on the rail needs
                            input in1:2b0ef75f07a619a6
```

<!-- berc:generated-end -->
