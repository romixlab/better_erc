# `SHORT-5` Supply pin shorted to ground, or ground pin to a rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on NET-5 |

**Missing:** the supplies of unused functions of more parts (VCCA of MAX 10); a supply that the datasheet wants on ground and that is powered.

**Data it needs:** graph, rails.

<!-- berc:facts-end -->

**Looks at.** Pin names or types, the power structure.

**What it catches.** A power-input pin (VDD, VCC, VIN, AVDD) on a ground net, or a ground pin (GND, VSS, VEE) on a positive rail.

**Why it matters.** Either the symbol's pins are swapped against the part, a power symbol was placed upside down, or a label joined a rail to ground. At power-up the part has no supply, and if both a rail and ground meet on it the regulator sees a short.

**Example.** A sensor's VDD pin connected to a `GND` power symbol that was meant for the neighbouring VSS pin, both pins one grid step apart: the sensor is unpowered, its IO pins back-feed it (`BKF-2`).

**How to check.** Pin names and types against the power structure (`NET-5`); combine with `WIRE-14` for the ground side. The supply pin of a 1-Wire device whose part data (`[part.one_wire]`) names it is left out on a ground: the data line powers the device then (`SER-22`).

A supply of a function that the board does not use is judged by the datasheet, where the part data has the rule (`[[part.unused_supply]]`). The USB supplies of an AM62x belong on ground when neither USB port is used, so they are not reported then. The USB supplies of a SAM E70 must be powered even when the USB is not used.

**Fix.** Rewire the pin; check the symbol pin numbers against the datasheet pinout.

**References.** KiCad "Ground pin not connected to ground net" (`ground_pin_not_ground`, 10.0), section "Pin electrical types"; catalogue `WIRE-14`. Texas Instruments AM62x data sheet, SPRSP58D, table 5-74. Microchip SAM E70/S70/V70/V71 data sheet, DS60001527J, section 59.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-5` reports on it.

### `short-5_fixture_short`

<div class="berc-sheet" markdown>
![The test schematic short-5_fixture_short](../../assets/schematics/short-5_fixture_short.svg#only-light){ width="2579" }
![The test schematic short-5_fixture_short](../../assets/schematics/short-5_fixture_short-dark.svg#only-dark){ width="2579" }
</div>

```text
  error      SHORT-5 #rxb   dut/U1.8 (VDD): supply pin on a ground, GND = dut/+3V3 = dut/GND = probe/GND
                            net GND = dut/+3V3 = dut/GND = probe/GND, part dut/U1, pin dut/U1.8
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
```

### `short-5_supply_pins_swapped`

<div class="berc-sheet" markdown>
![The test schematic short-5_supply_pins_swapped](../../assets/schematics/short-5_supply_pins_swapped.svg#only-light){ width="1502" }
![The test schematic short-5_supply_pins_swapped](../../assets/schematics/short-5_supply_pins_swapped-dark.svg#only-dark){ width="1502" }
</div>

```text
  error      SHORT-5 #ehk   U2.2 (GND): ground pin on a positive rail, +3V3
                            net +3V3, part U2, pin U2.2
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
  error      SHORT-5 #ysc   U1.1 (VDD): supply pin on a ground, GND
                            net GND, part U1, pin U1.1
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
```

### `short-5_unused_functions`

<div class="berc-sheet" markdown>
![The test schematic short-5_unused_functions](../../assets/schematics/short-5_unused_functions.svg#only-light){ width="1656" }
![The test schematic short-5_unused_functions](../../assets/schematics/short-5_unused_functions-dark.svg#only-dark){ width="1656" }
</div>

```text
  error      SHORT-5 #9yf   U2.2 (VDDA_3P3_USB): supply pin on a ground, GND; the USB is used
                            net GND, part U2, pin U2.2
                            supply of the USB = VDDA_3P3_USB (datasheet SPRSP58D table 5-74 p. 85)
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
  error      SHORT-5 #f7z   U3.2 (VDDUTMII): supply pin on a ground, GND; it has to be powered even if the USB is not used
                            net GND, part U3, pin U3.2
                            supply of the USB = VDDUTMII (datasheet DS60001527 section 59.1.1 p. 1945 and p. 1946)
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
  error      SHORT-5 #etd   U3.3 (VDDUTMIC): supply pin on a ground, GND; it has to be powered even if the USB is not used
                            net GND, part U3, pin U3.3
                            supply of the USB = VDDUTMIC (datasheet DS60001527 section 59.1.1 p. 1945 and p. 1946)
                            fix: rewire the pin; check the symbol's pin numbers against the datasheet pinout
```

SHORT-5 also fires on the test schematics of other checks: `gnd-3_split_ground_joints`, `lib-2_standard_pinouts`, `name-11_negative_regulators`.

<!-- berc:generated-end -->
