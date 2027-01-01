# `DBG-6` Power rail not monitored by an ADC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-5`, `NET-10`, `NET-12` |

**Missing:** switched rails that stay on the board.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The supplies that connectors and batteries bring in, the rails that firmware switches or selects, and the paths from both to ADC, current monitor and amplifier inputs (`NET-5`, `NET-10`, `NET-12`).

**What it catches.** A supply input of the board, a rail that firmware switches onto a connector, or a rail that firmware selects from several others, that no ADC channel can measure (directly or through a divider).

**Why it matters.** With an ADC on a rail the firmware can log brown-outs, refuse to start a motor on a weak supply, report a shorted output and tell support what the input voltage really was. It also turns many field returns into a log reading instead of a bench session.

**Example.** The firmware selects the IO reference rail of a board from three sources, or the rail is fed externally, but nothing can measure it, so the firmware has to trust that the level it set is the level on the pins. An ADC measurement closes the gap, and even a "reference present" input on a free GPIO helps.

**How to check.** On a board whose MCU has an ADC, follow resistors, transistors and analog switches from the rail to an analog input. An MCU's ADC pin counts with a divider to ground, or with a series resistor and nothing else on the pin; with other parts on the pin, the resistor is a pull-up. The analog or sense input of any other IC counts as it is.

- A supply input is a net that feeds a converter and gets its power from a connector or battery. One measurement anywhere along it is enough, in front of its diodes and switches or behind them. An input on a ground isolated from the MCU's is left out.
- A switched rail is the output of a load switch, regulator, transistor or analog switch that a port of the MCU or of an expander controls. It counts when it leaves the board on a connector, or when it comes from two or more rails. A power-good or fault output wired to the MCU is enough for a load switch or regulator.
- A rail that the MCU itself runs from is left out, and so is a switched rail that stays on the board and comes from one rail.
- The fix names ADC pins of the MCU that nothing is connected to, or says that none is free. It says neither where the ADC pins of the MCU are not known.

**Fix.** A divider into a free ADC pin (high-impedance with a small cap at the pin), or a supply monitor with an I2C interface (INA2xx class) where current is wanted too.

**References.** AoE3 chapter 13 (ADC inputs).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-6` reports on it.

### `dbg-6_free_adc_pin`

<div class="berc-sheet" markdown>
![The test schematic dbg-6_free_adc_pin](../../assets/schematics/dbg-6_free_adc_pin.svg#only-light){ width="1413" }
![The test schematic dbg-6_free_adc_pin](../../assets/schematics/dbg-6_free_adc_pin-dark.svg#only-dark){ width="1413" }
</div>

```text
  suggestion DBG-6 #v66     +VIN feeds U2 from J1, and no ADC input measures it: U1 cannot tell a weak supply from a good one
                            net +VIN
                            related: part J1, part U1, part U2
                            fix: a divider from the input to a free ADC pin, such as U1.14 (PA3) and U1.24 (PB12), with a small capacitor at the pin; or a supply monitor on I2C where the current matters too
```

### `dbg-6_unknown_adc_pins`

<div class="berc-sheet" markdown>
![The test schematic dbg-6_unknown_adc_pins](../../assets/schematics/dbg-6_unknown_adc_pins.svg#only-light){ width="1412" }
![The test schematic dbg-6_unknown_adc_pins](../../assets/schematics/dbg-6_unknown_adc_pins-dark.svg#only-dark){ width="1412" }
</div>

```text
  suggestion DBG-6 #dz8     +VIN feeds U2 from J1, and no ADC input measures it: U1 cannot tell a weak supply from a good one
                            net +VIN
                            related: part J1, part U1, part U2
                            fix: a divider from the input to a free ADC pin, with a small capacitor at the pin; or a supply monitor on I2C where the current matters too
```

### `dbg-6_unmeasured_rails`

<div class="berc-sheet" markdown>
![The test schematic dbg-6_unmeasured_rails](../../assets/schematics/dbg-6_unmeasured_rails.svg#only-light){ width="2554" }
![The test schematic dbg-6_unmeasured_rails](../../assets/schematics/dbg-6_unmeasured_rails-dark.svg#only-dark){ width="2554" }
</div>

```text
  suggestion DBG-6 #5cm     U5 switches /+5V_EXT, which leaves the board on J4, and no ADC input measures it: U1 cannot tell what voltage is really there
                            net /+5V_EXT
                            related: net +5V, part J4, part U1, part U5
                            fix: a supply monitor on I2C, since no ADC pin of U1 is free; or a divider from the rail to an ADC pin that something else can leave
  suggestion DBG-6 #6nj     /+VIN_A feeds U2 from J1, and no ADC input measures it: U1 cannot tell a weak supply from a good one
                            net /+VIN_A
                            related: part J1, part U1, part U2
                            fix: a supply monitor on I2C, since no ADC pin of U1 is free; or a divider from the input to an ADC pin that something else can leave
  suggestion DBG-6 #ynz     U6 connects /+VREF_IO to +3V3 and +5V, and no ADC input measures it: U1 cannot tell what voltage is really there
                            net /+VREF_IO
                            related: net +3V3, net +5V, part J7, part U1, part U6
                            fix: a supply monitor on I2C, since no ADC pin of U1 is free; or a divider from the rail to an ADC pin that something else can leave
```

DBG-6 also fires on the test schematics of other checks: `hs-17_esd_array_supply`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_same_address_on_linked_board`, `io-2_switch_selects`, `io-9_bootloader_outputs`, `io-9_fought_outputs`, `logic-4_total_current`, `pas-22_resistor_drift`, `pas-25_shunt_technology`, `pas-27_array_neighbours`, `short-5_fixture_short`, `usb-12_battery_devices`, `usb-12_vbus_open`.

<!-- berc:generated-end -->
