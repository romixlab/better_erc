# `ANA-27` Two-way current read in one direction only

<!-- berc:facts (written by `just book`) -->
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
<!-- berc:generated-end -->
