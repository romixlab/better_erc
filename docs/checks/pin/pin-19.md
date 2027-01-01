# `PIN-19` Joined pins of one part on different nets

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** Pins of one part that have the same name and carry one current: the outputs of a regulator, a load switch or another power source, the supply inputs of such a part with one output, and the drain and source pins of a single MOSFET.

**What it catches.** Such pins on different nets. In the list of candidates: some of the pins on the net and others open.

**What it leaves out.** Pins whose nets a resistor up to 100 Ω, a ferrite bead, an inductor, a fuse, a jumper or a net tie joins, such as two outputs with a ballast resistor each. A part with several channels whose pins share their names: a signal pin such as `EN` comes twice, or the pins are in different units of the symbol. Connectors. Joined pins with different names, such as `SW` and `SWA`: the part data states those as a tie, which the checks on required connections read.

**Why it matters.** The part joins the pins inside, so the two nets are shorted through its package, and one pin may carry the current that two were meant for. In the layout the second net is a separate one, and nothing says that its copper is missing.

**Example.** A load switch with its output on pins 5 and 6. The net was renamed at pin 5 only, so the loads hang on `VOUT` and pin 6 sits alone on `VOUT_1`.

**How to check.** For each power part, compare the nets of all pins with the same name.

**Fix.** All pins of the terminal on one net. A pin that the datasheet allows open gets a waiver with the section that says so.

**References.** TI TPS22965 datasheet, SLVSBJ0 (two pins each for VIN and VOUT).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
