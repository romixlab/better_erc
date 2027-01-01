# `ANA-27` Two-way current read in one direction only

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-10, CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The shunts whose current flows both ways, and what reads each of them: a current-sense amplifier, an op-amp with its resistors, or an ADC input of a controller.

**What it catches.** A reading that is referred to ground, so that it is right in one direction and zero in the other. Examples are an INA180 on the shunt of a battery that the board also charges, an INA181 with its REF pin on ground in a motor phase, and an ADC input straight on a shunt to ground.

**Why it matters.** The output of the amplifier cannot fall below ground. For one of the two directions the firmware reads no current at all, whatever flows. A battery gauge counts the discharge and never the charge, and a motor controller does not see half of each period. Nothing looks broken on the bench, because the other direction reads well.

**Example.** An INA180A2 measures a 20 mΩ shunt between a lithium cell and the node of its charger and regulator. At 500 mA of load it gives 0.5 V. At 500 mA of charge current it gives 0 V, the same as at no current.

**How to check.** Find out first which way the current flows. better_erc takes it from three sources. The project file may state it: `bidirectional = true` under `[nets."NAME"]` of a net of the shunt in the [project file](../../project-file.md). The circuit shows it for a battery whose charger and load are both on the other side of the shunt, in its supply lead or its return. The circuit also shows it for a motor whose two ends are on half bridges of transistors. Then look at the output at no current. It is at ground when every reference pin is on ground, and on a part without a reference pin that the part data marks as reading one direction (`one_way_sense`). An op-amp counts when its resistors go only to the shunt, ground, and its output, and its negative supply is on ground. An ADC input counts when no resistor lifts it to a rail.

Nothing is reported when a second reader on the shunt covers the other direction, such as an amplifier with its inputs swapped, or when a reader is not understood. `bidirectional = false` states that the current flows one way, whatever the circuit allows. A board whose connector may carry current both ways gives no finding without the project's word. The range of the reading is [`ANA-15`](ana-15.md)'s.

The defaults of `max_shunt` and `max_filter` are chosen values, not datasheet figures.

**Fix.** Use a part with a reference input and put the reference at half the supply, from a source of low resistance. Or add a second amplifier with its inputs swapped. For an ADC input or an op-amp, add a bias that lifts the signal at no current.

**References.** INA180 SBOS741H §9.2.3 (the output of a unidirectional configuration cannot fall below ground); INA181 SBOS793H (reference input for bidirectional currents).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-27"]`, or for one run with `--set ANA-27.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-27.max_shunt` | 1 ohm | a resistor below this is a shunt or a part of the supply path |
| `ANA-27.max_filter` | 1000 ohm | the most resistance of a filter between the shunt and a sense input |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-27` reports on it.

### `ana-27_battery_shunt`

```text
  warning    ANA-27 #1gj    U3 reads the current of R1 in one direction only, as it has no reference input to raise its output, but U1 charges BT1 through it and U2 loads the battery: the charge current reads as zero
                            part R1, part U3
                            related: net /BAT_A, net /CELL_A, part BT1, part U1, part U2
                            U3 directions = 1 (datasheet SBOS741H section 9.2.3 p. 26, the output cannot fall below ground for negative inputs, block diagram p. 18)
                            fix: a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped
  warning    ANA-27 #t4b    U4 reads the current of R2 in one direction only, as its reference input is on ground, but U1 charges BT1 through it and U2 loads the battery: the charge current reads as zero
                            part R2, part U4
                            related: net /CELL_A_N, net GND, part BT1, part U1, part U2, pin U4.6
                            fix: a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped
```

### `ana-27_motor_phase`

```text
  warning    ANA-27 #gqa    U1 reads the current of R1 in one direction only, as its reference input is on ground, but it is in a phase of M1, which two half bridges drive: one direction reads as zero
                            part R1, part U1
                            related: net /MOT_A, net /PHA, part M1, pin U1.6
                            fix: a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped
```

### `ana-27_stated_direction`

```text
  warning    ANA-27 #01w    U1 reads the current of R1 in one direction only, as its ADC reads no voltage below ground, but the project states that the current of /SHUNT1 flows both ways: one direction reads as zero
                            part R1, part U1
                            related: net /SHUNT1, net GND, pin U1.11
                            /SHUNT1 bidirectional = true (project ana-27_stated_direction.berc.toml nets."/SHUNT1".bidirectional)
                            fix: a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped
  warning    ANA-27 #6vem   U2 reads the current of R2 in one direction only, as its network refers the output to ground, and so does its negative supply, but the project states that the current of /SHUNT2 flows both ways: one direction reads as zero
                            part R2, part U2
                            related: net /SHUNT2, net GND, pin U2.1
                            /SHUNT2 bidirectional = true (project ana-27_stated_direction.berc.toml nets."/SHUNT2".bidirectional)
                            fix: a reference at half the supply on a part with a reference input, such as INA181 or INA240, or a second amplifier with its inputs swapped
```

<!-- berc:generated-end -->
