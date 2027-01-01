# `MUX-9` Pin of the module's flash, or an input-only pin, as an IO

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-10, CFG-5 |

**Missing:** part data of chips and modules other than the ESP32, ESP32-S2 and ESP32-S3 families.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`IO-1`](../io/io-1.md).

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

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-9` reports on it.

### `mux-9_module_pins`

```text
  error      MUX-9 #2wc     U4.4 SENSOR_VP is input only, but input U5.1 (~{CS}) needs a driver and nothing else on the net is one
                            net /CS_FLASH, pin U4.4
                            related: pin U5.1
                            U4.4 SENSOR_VP output driver = none (ESP32-WROOM-32E table 3 p. 11, type I) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            /CS_FLASH level = held at +3V3 by resistors (derived the resistors on the net)
                            fix: move the signal to a GPIO with an output; keep this pin for an input
  error      MUX-9 #7ky     U4.7 IO35 is input only, but transistor Q1.1 (G) needs a driver and nothing else on the net is one
                            net /GATE, pin U4.7
                            related: pin Q1.1
                            U4.7 IO35 output driver = none (ESP32-WROOM-32E table 3 p. 11, type I) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            /GATE level = held at GND by resistors (derived the resistors on the net)
                            fix: move the signal to a GPIO with an output; keep this pin for an input
  error      MUX-9 #xb2     U4.6 IO34 is input only, but LED D2 needs a driver and nothing else on the net is one (also IO-1)
                            net /LED_IN, pin U4.6
                            related: part D2
                            U4.6 IO34 output driver = none (ESP32-WROOM-32E table 3 p. 11, type I) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            fix: move the signal to a GPIO with an output; keep this pin for an input
  error      MUX-9 #j8c     U4.5 SENSOR_VN is input only, but the SDA line of an I2C bus must be pulled low and nothing else on the net is one
                            net /SDA, pin U4.5
                            U4.5 SENSOR_VN output driver = none (ESP32-WROOM-32E table 3 p. 11, type I) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            /SDA level = held at +3V3 by resistors (derived the resistors on the net)
                            fix: move the signal to a GPIO with an output; keep this pin for an input
  error      MUX-9 #g3w     U1.17 (SHD/SD2) is used for D1, but the flash or PSRAM inside U1 is on it
                            part U1, pin U1.17
                            related: part D1
                            U1.17 SHD/SD2 inside the part = on the part's own memory (ESP32-WROOM-32 table 2 p. 9, note 2 p. 10) (partdb builtin:espressif/esp32-wroom-32.toml ESP32-WROOM-32)
                            fix: move the signal to a free GPIO and leave the memory's pins open
  error      MUX-9 #x62     U1.18 (SWP/SD3) is tied to GND, but the flash or PSRAM inside U1 is on it
                            part U1, pin U1.18
                            related: net GND
                            U1.18 SWP/SD3 inside the part = on the part's own memory (ESP32-WROOM-32 table 2 p. 9, note 2 p. 10) (partdb builtin:espressif/esp32-wroom-32.toml ESP32-WROOM-32)
                            fix: move the signal to a free GPIO and leave the memory's pins open
  error      MUX-9 #pcx     U1.19 (SCS/CMD) and U1.20 (SCK/CLK) are used for J1, but the flash or PSRAM inside U1 is on them
                            part U1, pin U1.19, pin U1.20
                            related: part J1
                            U1.19 SCS/CMD inside the part = on the part's own memory (ESP32-WROOM-32 table 2 p. 9, note 2 p. 10) (partdb builtin:espressif/esp32-wroom-32.toml ESP32-WROOM-32)
                            fix: move the signal to a free GPIO and leave the memory's pins open
  error      MUX-9 #qw5     U2.27 (IO16) is used for U3, but the flash or PSRAM inside U2 is on it
                            part U2, pin U2.27
                            related: part U3
                            U2.27 IO16 inside the part = on the part's own memory (ESP32-WROOM-32E table 3 note 3 p. 12) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            fix: move the signal to a free GPIO and leave the memory's pins open
```

<!-- berc:generated-end -->
