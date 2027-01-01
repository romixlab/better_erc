# `LVL-16` Isolator whose default output is unsafe

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** Outputs of digital isolators whose default level is in the [part data](../../part-database.md), and what that level does on their net and behind series resistors.

**What it catches.** An output that goes to the level that switches something on while the input side has no supply: at the input of a gate driver, at the transistor of a relay, motor or solenoid, or at the driver enable of a transceiver.

**Why it matters.** Both sides of an isolator rarely start together. Until the input side has its supply, and again when it fails, the outputs go to a fixed level. Isolators come in two variants for it, high and low. With the wrong one a motor bridge or relay is on while nothing controls it, and an RS-485 node holds the bus.

**Example.** An ISO7720 (default high) between a processor and the UCC27517A of a heater switch. The 12 V side is up first, and the heater is on until the processor side has started. The ISO7720F (default low) keeps it off.

**How to check.** For each output with a default level, look at the parts on its net and behind series resistors. The inputs of a gate driver that turn an output on come from the part data. A transistor counts if the level closes it and it has a relay, motor or solenoid at its output. A transistor that only pulls a signal, a reset and a plain logic input say nothing of what is safe, so they are not judged.

**Fix.** The variant with the other default level. For the ISO77xx family the suffix F is the variant with a default of low.

**References.** TI ISO7720, ISO7721 datasheet SLLSEP3G table 8-2; TI ISO7740, ISO7741, ISO7742 datasheet, device functional modes.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
