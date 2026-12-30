# `BOOT-2` Strapping pin that another device may drive at reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-9, NET-10 |

**Missing:** whether the other part has its supply when the strap is read; a part that a supervisor or another controller holds in reset; i.MX straps; PHY LEDs.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The strap pins that the part database marks, the BOOT0 pins of MCUs that are also GPIOs, what holds each at its level, and the outputs of other parts on the same line.

**What it catches.** A strap pin whose line another part's push-pull output can drive while the strap is read, with too little resistance in between for the strap to win. Example: the time pulse of a GNSS receiver on the BOOT0 pin of an MCU.

**Why it matters.** The strap's resistor sets the level only if nothing else drives the pin while it is sampled. Another part that powers up first, runs its own reset sequence, or outputs a clock overrides it.

**Example.** ESP32 GPIO0 used as the RMII reference clock input from an Ethernet PHY: the clock runs during power-up and can latch GPIO0 low, so the chip enters download mode (ESP32 checklist, Ethernet MAC). The same shape on a LAN8720A: an LED from LED1 to VDD2A is a pull-up on the REGOFF strap, which turns the PHY's internal regulator off (LAN8720A §3.7.3). Other cases are a UART bridge on GPIO0 of an ESP32, and a card or a display on a boot configuration pin of an i.MX.

**How to check.** For each strap held at one level by a resistor or by the pull inside the part, follow its line through at most two series resistors to the push-pull outputs of other fitted ICs. The strap wins if the series resistor is large enough against the strap resistor: the limit is the setting `load_share_max` of [BOOT-9](boot-9.md), which also reports the outputs with a known level in reset, UART outputs and clock outputs. Not reported are open-drain outputs and flags, SPI data outputs, pins of programmable parts, bus transceivers on an MCU ([MUX-4](../mux/mux-4.md)), pins that are straps themselves, and gates, translators and switches, which pass on another level. A BOOT0 pin that is not a GPIO is left out, because a part on it is there to choose the boot memory. A part that a pull holds disabled or in reset, and that only a pin of the strapped MCU can wake, is left out too. Whether the other part has its supply at that moment is not evaluated.

**Fix.** Move the signal off the strap, gate it until after the latch (a buffer with OE, or the other part held in reset), or use a strong strap with a series resistor towards the other driver (`BOOT-9`).

**References.** ESP32 checklist (Strapping Pins, Ethernet MAC); ESP32 Series Datasheet version 5.3, table 3-1 and table 3-2; LAN8720A §3.7, §3.7.3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-2` reports on it.

### `boot-2_shared_straps`

<div class="berc-sheet" markdown>
![The test schematic boot-2_shared_straps](../../assets/schematics/boot-2_shared_straps.svg#only-light){ width="1387" }
![The test schematic boot-2_shared_straps](../../assets/schematics/boot-2_shared_straps-dark.svg#only-dark){ width="1387" }
</div>

```text
  error      BOOT-2 #pwe    strap U1.61 (PB8-BOOT0) shares its line with an output of another part, U2.3 (TIMEPULSE): if that part drives it while the strap is read at reset, R1 does not win
                            pin U1.61
                            related: part R1, part U2, pin U2.3
                            U1.61 = BOOT0, read at reset (vendor MCU pin data)
                            U2.3 = a push-pull output (sch boot-2_shared_straps.kicad_sch)
                            R1 strap resistance = 10 kΩ (derived sum of the resistors to the rail or ground)
                            fix: move the signal to another pin, keep U2 in reset or its output off until the strap is read, or put a series resistor of several times the strap resistor towards it
                            input in1:3e7f00ecc1b6969f
  error      BOOT-2 #21m    strap U5.14 (IO12) shares its line with an output of another part, U6.3 (TIMEPULSE): if that part drives it while the strap is read at reset, the pull inside the part does not win
                            pin U5.14
                            related: part U6, pin U6.3
                            U5.14 = read at reset (ESP32-WROOM-32E table 4 p. 13, table 3 p. 11, section 4.2 p. 15) (partdb builtin:espressif/esp32-wroom-32e.toml ESP32-WROOM-32E/32UE)
                            U6.3 = a push-pull output (sch boot-2_shared_straps.kicad_sch)
                            fix: move the signal to another pin, keep U6 in reset or its output off until the strap is read, or put a series resistor of several times the strap resistor towards it
                            input in1:f35e28abb1ec70d2
```

### `boot-2_waiting_output`

<div class="berc-sheet" markdown>
![The test schematic boot-2_waiting_output](../../assets/schematics/boot-2_waiting_output.svg#only-light){ width="1289" }
![The test schematic boot-2_waiting_output](../../assets/schematics/boot-2_waiting_output-dark.svg#only-dark){ width="1289" }
</div>

```text
  error      BOOT-2 #0r7    strap U3.61 (PB8-BOOT0) shares its line with an output of another part, U4.3 (TIMEPULSE): if that part drives it while the strap is read at reset, R3 does not win
                            pin U3.61
                            related: part R3, part U4, pin U4.3
                            U3.61 = BOOT0, read at reset (vendor MCU pin data)
                            U4.3 = a push-pull output (sch boot-2_waiting_output.kicad_sch)
                            R3 strap resistance = 10 kΩ (derived sum of the resistors to the rail or ground)
                            fix: move the signal to another pin, keep U4 in reset or its output off until the strap is read, or put a series resistor of several times the strap resistor towards it
                            input in1:ebf33a847f761f12
```

BOOT-2 also fires on the test schematics of other checks: `boot-3_module_straps`, `boot-8_waiting_hubs`, `ser-21_modem_lines`.

<!-- berc:generated-end -->
