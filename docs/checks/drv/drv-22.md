# `DRV-22` Parallel LEDs share one resistor

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** LEDs, and strings of LEDs in series, between the same two nets and the same way round, and the one resistor or constant-current output that sets the current of all of them together.

**What it catches.** Two or more LEDs or strings in parallel behind one resistor or one current output. Nothing divides the current between them: the string with the lowest forward voltage takes most of it.

**Why it matters.** The current of an LED rises steeply with its voltage, and the forward voltage differs from part to part by a few hundred millivolts within one data sheet. So one LED is bright and the others stay dim. The bright one also warms up, its forward voltage falls, and it takes still more. With indicators this is only ugly. With power LEDs the first one fails, and then the next one takes its current.

**Example.** Four white indicator LEDs on one 47 Ω resistor. One of them has a forward voltage of 2.9 V, the others 3.2 V, and it carries nearly the whole current.

**How to check.** LEDs of the same direction between the same two nets form a group. From both ends of the group the way is followed through transistors, switches, fuses, ferrites and other groups in series, up to the first resistor or constant-current output. Where the current branches on the way, nothing is reported. Not reported either: two LEDs the opposite way round, LEDs with a resistor each, and the LEDs of one package, which come from one batch, unless they differ in colour. LEDs without any limit are `DRV-17`'s.

The finding is a suggestion. From a shared current of `warn_current` (0.1 A, a chosen value) it is a warning. The current is the one the project file states for a net of the LEDs (`current` under `[nets]`), or the one a resistor between two known voltages lets through.

**Fix.** A resistor of its own for each LED or string. Or put the LEDs in series and raise the supply, so that all carry the same current.

**References.** EasyEDA schematic checklist, C-IND-04; Wikipedia, *LED circuit* (LEDs in parallel).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
