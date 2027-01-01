# `MUX-9` Pin of the module's flash, or an input-only pin, as an IO

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The pins that the [part data](../../part-database.md#gpio-limits) of an MCU or a module marks as no plain GPIO: pins with the flash or PSRAM inside the part on them, and pins without an output driver. For each, what the schematic puts on its net.

**What it catches.** A signal, a card socket, a rail or ground on a pin that the part's own memory uses. An LED, a gate, a chip select or an I2C line on a pin that can only read.

**Why it matters.** The symbol of a module shows these pins like any other. A load on a memory pin corrupts the instruction fetches, so the module resets at random or does not start. An input-only pin never drives its net, whatever the firmware does. Both need a new board.

**Example.** On an ESP32-WROOM-32, `IO6` to `IO11` are led out, but the flash of the module is on them. `IO34`, `IO35`, `SENSOR_VP` and `SENSOR_VN` have no output driver and no pull resistors. In the variants with PSRAM the memory takes `IO16` too, so the order code decides.

**How to check.** The code is `erc_checks/src/mux/mux_9.rs`. A memory pin is a finding when:

- The pin is on a rail or on ground.
- A fitted IC, LED, transistor, switch or card socket is on the net, directly or behind resistors. An IC counts only if the direction of its pin is known.

A memory outside the part shares these pins on purpose and is not reported. A header or a pull resistor alone is not reported either.

An input-only pin is a finding when nothing else on the net can drive it, and the net has one of these loads:

- An LED that gets its current from the net.
- The gate or base of a transistor, without a pull-up.
- A control, clock or data input of another IC, without a pull-up. For a chip select only a pull to its active level counts.
- SDA of an I2C bus with plain devices only, or SCL of one where all devices only read it.

A connector, a button, an output or another GPIO on the net may drive it, so the pin may be the reader, and nothing is reported.

**Fix.** Move the signal to a free GPIO. Leave the pins of the memory open, and keep input-only pins for inputs.

**References.** Espressif *ESP32-WROOM-32 Datasheet* v3.8, table 2 and note 2; *ESP32-WROOM-32E & ESP32-WROOM-32UE Datasheet* v2.1, table 3 and note 3; *ESP32 Series Datasheet* v5.3, section 2.6 and the GPIO section; *ESP32-S3 Series Datasheet* v2.2, section 2.6.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
