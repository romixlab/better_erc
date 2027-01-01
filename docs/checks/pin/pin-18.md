# `PIN-18` Supply too low for a function that is used

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, CFG-2 |

**Missing:** ADC and DAC, whose use a pin shared with other functions does not show.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The functions that the [part data](../../part-database.md) gives a lowest supply of their own (`function_supply`), the voltage of the rail on those supply pins, and whether the board uses the function.

**What it catches.** A rail inside the range of the part, and below what USB needs, on a board that uses USB: a data line of the part leads to a USB connector, a hub or another USB part, also through series resistors, chokes and switches.

**What it leaves out.** USB pins that are open or used for something else. A rail whose voltage is not known, and one that reaches the limit within its tolerance. Functions other than USB.

**Why it matters.** The controller runs, the firmware runs, and USB does not enumerate, or only with some hosts. The table of operating conditions shows the supply as right, because the limit of the function stands in another table or in a note.

**Example.** A SAM E70 on 2.5 V with a USB connector: the part works from 1.7 V, and its USB needs 3.0 V. The supply of the USB transceiver of an STM32H7 (VDD33USB) has the same limit.

**How to check.** For each interface in use, look up the supply range in its own table of the datasheet, not in the general operating conditions.

**Fix.** A rail of 3.3 V on the supply pin of the function. Where the part has no pin of its own for it, the whole part at 3.3 V.

**References.** Microchip SAM E70/S70/V70/V71 data sheet DS60001527, section 7.2; ST AN5419 (VDD33USB from 3.0 V to 3.6 V).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-18` reports on it.

### `pin-18_usb_on_low_supply`

<div class="berc-sheet" markdown>
![The test schematic pin-18_usb_on_low_supply](../../assets/schematics/pin-18_usb_on_low_supply.svg#only-light){ width="2693" }
![The test schematic pin-18_usb_on_low_supply](../../assets/schematics/pin-18_usb_on_low_supply-dark.svg#only-dark){ width="2693" }
</div>

```text
  error      PIN-18 #7z8    U4 uses USB (U4.3 (PA11) leads to U5.3 (USBDM_UP)), which needs 3 V at VDD, and +1V8 has 1.8 V
                            net +1V8, part U4
                            related: pin U4.1, pin U4.3, pin U5.3
                            USB lowest supply = 3 V (datasheet DS8626 table 58 p. 130; from 2.7 V on with weaker figures)
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            fix: a rail of 3.3 V for the supply pin that the function uses, with level shifting of the other lines where they need it
                            input in1:16d9a639ee52c96d
  error      PIN-18 #n61    U1 uses USB (U1.44 (PA11) leads to J4.2 (D-)), which needs 3 V at VDD, and +2V5 has 2.5 V
                            net +2V5, part U1
                            related: pin J4.2, pin U1.44, pin U1.64
                            USB lowest supply = 3 V (datasheet DS5319 table 45 p. 73)
                            +2V5 voltage = 2.5 V (derived voltage from the net name)
                            fix: a rail of 3.3 V for the supply pin that the function uses, with level shifting of the other lines where they need it
                            input in1:10843bc17960cfc4
```

<!-- berc:generated-end -->
