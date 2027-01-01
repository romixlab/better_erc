# `SEQ-12` Supervisor or watchdog output that resets nothing

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The reset and watchdog outputs of supervisors, by their [part data](../../part-database.md) (`supervisor`) or the symbols of the library `Power_Supervisor`, and what is on their nets. Also the watchdog input.

**What it catches.** A supervisor none of whose outputs reaches an input, a transistor or a connector: they are open, or lead to pull-ups, capacitors, LEDs, buttons and test points alone. In the list of candidates: a watchdog input that is open, tied to a supply or ground, or leads to nothing that toggles it, on a watchdog whose output does reset something.

**What it leaves out.** A watchdog whose datasheet says that an open input turns it off, and one with a pin that may turn it off or set its time. An output on a power net, where it may hold an enable by a strap.

**Why it matters.** The supervisor is on the board and in the BOM, so a review takes the reset for covered. A broken net label is enough to lose it, and the fault shows only with a slow or a bad supply. A watchdog that nothing kicks does the reverse: it resets the board at each timeout.

**Example.** The open-drain output of a supervisor goes to a net `NRST_MCU` with a 10k pull-up and a test point, and the controller has its reset pin on `NRST`.

**How to check.** Follow each output through series resistors, diodes and jumpers to the part that it resets. For a watchdog, find the pin of the controller that toggles the input, and read in the datasheet what an open input does.

**Fix.** The output to the reset of the controller or to the enable of the supply it guards. The watchdog input to a pin of the controller, or to the state that the datasheet gives for no watchdog.

**References.** TI TPS382x datasheet, SLVS165 (WDI left open turns the watchdog off).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
