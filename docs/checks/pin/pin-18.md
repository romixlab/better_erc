# `PIN-18` Supply too low for a function that is used

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The functions that the [part data](../../part-database.md) gives a lowest supply of their own (`function_supply`), the voltage of the rail on those supply pins, and whether the board uses the function.

**What it catches.** A rail inside the range of the part, and below what USB needs, on a board that uses USB: a data line of the part leads to a USB connector, a hub or another USB part, also through series resistors, chokes and switches.

**What it leaves out.** USB pins that are open or used for something else. A rail whose voltage is not known, and one that reaches the limit within its tolerance. Functions other than USB.

**Why it matters.** The controller runs, the firmware runs, and USB does not enumerate, or only with some hosts. The table of operating conditions shows the supply as right, because the limit of the function stands in another table or in a note.

**Example.** A SAM E70 on 2.5 V with a USB connector: the part works from 1.7 V, and its USB needs 3.0 V. The supply of the USB transceiver of an STM32H7 (VDD33USB) has the same limit.

**How to check.** For each interface in use, look up the supply range in its own table of the datasheet, not in the general operating conditions.

**Fix.** A rail of 3.3 V on the supply pin of the function. Where the part has no pin of its own for it, the whole part at 3.3 V.

**References.** Microchip SAM E70/S70/V70/V71 data sheet DS60001527, section 7.2; ST AN5419 (VDD33USB from 3.0 V to 3.6 V).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
