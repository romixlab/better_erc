# `RATE-32` Surge stages without an impedance between them

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** Gas discharge tubes and varistors, and the transient voltage suppressors (TVS) between the same two lines, with the resistance between the two parts. The voltages come from the part database, or from a value in volts.

**What it catches.** A gas discharge tube or varistor with a TVS behind it and nothing in the line between them. The TVS then clamps the line below the voltage at which the other part starts to conduct.

**Why it matters.** The two stages are meant to share the work: the TVS is fast and holds the line low, the gas tube is slow but takes thousands of amperes. The TVS turns on first. Only the voltage across an impedance between the two can lift the line at the gas tube to its sparkover voltage. Without that impedance the gas tube never fires, and the small TVS takes the whole surge until it fails.

**Example.** A 90 V gas tube and an SMBJ12CA sit straight on an RS-485 line. The TVS clamps at 19.9 V at its rated pulse current of 30.2 A, and the tube fires at 72 V at the earliest. With 10 Ω between them, the breakdown voltage of the TVS (13.3 V) and 60 V across the resistor make 73 V at the tube from 6 A on.

**How to check.** For each gas tube and varistor, find the TVS diodes between the same two lines, over links and resistors. Take the clamping voltage of the TVS at its rated pulse current and add the voltage across the resistors at that current. Compare the sum with the lowest sparkover voltage of the tube (the DC value, which is below the one for a fast pulse), or with the lowest voltage of the varistor at 1 mA. If the sum is lower, the TVS is past its rating before the other part takes anything.

With nothing between the parts this is a warning. With resistors between them that are too small it is a candidate: a pulse shorter than the rated one may be larger, and may fire the tube in time. An inductor, a ferrite bead or a fuse between the parts is an impedance, and the check says nothing. A value that gives only the nominal voltage counts with the widest tolerance: 25 % for a gas tube, 10 % for a varistor. If a voltage is not known, a note names the parts. A tube to another ground than the TVS is left out, and so is a spark gap in the copper, whose voltage no datasheet states.

**Fix.** A resistor, an inductor or a resettable fuse in the line between the two stages. Choose it so that the voltage across it at the rated pulse current of the TVS, with the clamping voltage added, is above the highest sparkover voltage.

**References.** H. W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), section 14.3.8 "Hybrid Protection Network". Bourns, 2035-xx-SM series datasheet, REV. R ([bourns.com](https://www.bourns.com/docs/product-datasheets/2035-xx-sm.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
