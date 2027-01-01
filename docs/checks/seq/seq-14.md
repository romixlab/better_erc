# `SEQ-14` Supply ramp outside what the part allows

<!-- berc:facts (written by `just book`) -->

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

<!-- berc:generated-end -->
