# `SEQ-11` Supervisor threshold wrong for its rail or load

<!-- berc:facts (written by `just book`) -->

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

<!-- berc:generated-end -->
