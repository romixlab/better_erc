# `DRV-20` RDS(on) only specified at a gate voltage above the drive available

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-5 |

<!-- berc:facts-end -->

**Looks at.** VGS of the RDS(on) spec (part data), the drive level.

**What it catches.** A MOSFET whose datasheet gives RDS(on) only at a gate voltage higher than the drive the board provides (a 10 V-rated FET driven at 3.3 or 5 V).

**Why it matters.** Above VGS(th) the FET conducts, but RDS(on) falls steeply with VGS until it reaches the specified value. With only 10 V figures in the datasheet, the resistance at 3.3 V is not guaranteed at all: the typical curve may show a few times the rated value, and the worst-case part is worse. The FET heats in proportion. `DRV-1` asks whether it turns on; this asks whether it turns on enough.

**Example.** An IRF540N, RDS(on) specified only at VGS = 10 V, as the load switch for 3 A from a 5 V gate drive: on the typical curve it carries the current, on a part at the edge of VGS(th) it dissipates watts.

**How to check.** The lowest VGS at which the part data specifies RDS(on) against the gate drive; report the current through the FET where known.

**Fix.** A logic-level part specified at the drive voltage (RDS(on) at 2.5 V or 4.5 V), or more gate drive.

**References.** AN11158 §2.6.1 (Fig. 8, RDS(on) as a function of VGS); SLVA716 §2.3; catalogue `DRV-1`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
