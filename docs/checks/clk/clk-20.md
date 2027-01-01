# `CLK-20` Crystal line led to a connector

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The two lines of each fitted crystal on the oscillator of an IC, and the connectors on them.

**What it catches.** A crystal line that also goes to a header or another connector, directly or over fitted 0 Ω links.

**Why it matters.** The oscillator works with a few microamperes and a load capacitance of some picofarads. The track to a header, its pins and a cable add capacitance and pick up noise. The crystal then runs off frequency, starts late or does not start. A 32.768 kHz crystal reacts most, because its oscillator is the weakest.

**Example.** A breakout board leads every pin of its MCU to the header row, including the two pins with the 32.768 kHz crystal. The clock runs on the bare board and stops as soon as the board sits in a breadboard.

**How to check.** From both lines of the crystal, better_erc (`erc_checks/src/clk/clk_20.rs`) follows up to two links in a row: 0 Ω resistors, closed jumpers, ferrite beads and resistors of up to `link_max` (1 kΩ). A connector pin there is a finding. `link_max` is a chosen value. It includes the drive resistor of a crystal, whose far side is still the oscillator's output.

A link that is not fitted keeps the connector off the crystal and is the right way to have the option. Test points are not reported. A crystal without an IC on its lines is not judged, because its oscillator is on another board.

**Fix.** Keep the lines of the crystal off connectors. To use the pins as GPIOs on a build without the crystal, lead them over 0 Ω links beside the crystal, and fit either the links or the crystal.

**References.** ST AN2867 *Oscillator design guide*, layout guidelines for the crystal lines.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
