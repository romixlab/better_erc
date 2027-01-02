# Part files

Read when berc takes a part for something else than it is, or does not know a limit or pin that a check needs.

<!-- berc:from section project-file.md#part-files-of-the-project -->

Part data are facts from a datasheet, such as the input range of a regulator. To add part data of your own, put TOML files in a directory named `parts` beside the project file:

```text
board.kicad_pro
board.berc.toml
parts/
  regulators.toml
```

`berc check` reads every `.toml` file directly in that directory, and needs no entry in the project file for it. It skips hidden files, subdirectories, and files ending in `.lock.toml`, because a parts snapshot may be kept there. A project has at most 256 part files of at most 4 MiB each; more files or a larger one stop the run.

<!-- berc:from-end -->

## An entry

<!-- berc:from section part-database.md#an-entry -->

This file describes a fictional regulator family:

```toml
[docs]
DS1234 = "Example Semiconductor EX100, DS1234 Rev. 3, May 2024"

[[part]]
name = "EX100"
match = ["EX100*"]

[part.figures]
vin = { min = 2.0, max = 5.5, doc = "DS1234 table 6.3 p. 4" }
vin_abs_max = { max = 6.0, doc = "DS1234 table 6.1 p. 4" }

[[part.pin]]
names = ["EN"]
supply = "IN"
abs_max = { above_supply = 0.3 }
vih = { volts = 0.9 }
vil = { volts = 0.4 }
when_open = "forbidden"
doc = "DS1234 table 6.1 p. 4, table 6.5 p. 5"

[[part.required]]
pins = ["BST"]
kind = "capacitor"
to = { pin = "SW" }
value = { typ = 100e-9, doc = "DS1234 section 8.2 p. 11" }
doc = "DS1234 p. 3"

[[part.variant]]
match = ["EX10033*"]
figures.vout = { min = 3.234, typ = 3.3, max = 3.366, doc = "DS1234 table 6.5 p. 5" }
```

`[docs]` lists the documents of the file. Each key is a document's ID, preferably its printed number, and the text gives the maker, the parts, the revision and the date.

Each `[[part]]` table is an entry. Only `name` is always required, and no two entries have the same name. An entry with variants may leave out `match`.

`class` states what kind of part the entry describes, such as `class = "load switch"`. It wins over what the symbol says and over the designator, so give it where a symbol often has no telling description. The values are `"analog switch"`, `"comparator"`, `"FPGA"`, `"IC"`, `"isolator"`, `"load switch"`, `"MCU"`, `"op-amp"`, `"oscillator"`, `"SoC"`, `"solid-state relay"`, and these, alone or with a kind in front, as in `"buck regulator"`:

- `"regulator"`: `LDO`, `buck`, `boost`, `buck-boost`, `charger`
- `"translator"`: `pass-FET`, `auto-direction`, `direction-pin`, `buffer`
- `"memory"`: `flash`, `EEPROM`, `SRAM`, `DRAM`, `FRAM`
- `"transceiver"`: `CAN`, `LIN`, `RS-485`, `RS-232`, `USB`, `Ethernet PHY`

A transistor has its polarity in front: `"N-channel MOSFET"`, `"P-channel MOSFET"`, `"NPN BJT"` or `"PNP BJT"`. Leave the class out for a part with one of each. [LIB-11](https://berc.vhrd.tech/book/checks/lib/lib-11/) compares it with the symbol.

All values are in SI base units: volts, amperes, farads, ohms, hertz, seconds, metres. Ratings of P-channel MOSFETs are magnitudes, without a sign.

### The source of each value

Every `doc` starts with an ID from `[docs]`, followed by the table, section or page. Page numbers count the pages of the PDF file. A condition that changes the meaning of the value, such as a temperature or a pulse shape, goes at the end.

A value that the datasheet does not state is left out. A check that needs it then reports nothing for the part.

<!-- berc:from-end -->

## Pins

<!-- berc:from section part-database.md#pins -->

Each `[[part.pin]]` table describes one pin, or several pins with the same limits. Several tables may name the same pin, for example one with the limits of all GPIOs and one with the pull-up of a few of them. The pin then has the keys of all these tables, but no key may be given twice for one pin.

| Key | Meaning |
|---|---|
| `names` | The pin names as the datasheet writes them. Case, overbars and similar decoration do not matter. |
| `supply` | The part's supply pin that relative levels refer to |
| `abs_max` | The absolute maximum voltage against ground |
| `operating_max` | The highest voltage of the recommended operating range |
| `operating_min` | The lowest voltage of the recommended operating range, for a supply pin |
| `vih`, `vil` | The lowest voltage that is guaranteed to read high, and the highest that is guaranteed to read low |
| `when_open` | What the datasheet says of the pin left open: `"allowed"`, `"forbidden"`, or `"required"` for a pin that must not be connected |
| `pull` | An internal pull: `side` is `"up"` or `"down"`, and `ohms` is a figure |
| `reset` | The state after power-up: `"high_z"`, `"low"`, `"high"`, `"pull_up"`, `"pull_down"` or `"analog"` |
| `reset_input` | `true` for a pin that is an input with its buffer on, and without a pull, from reset until firmware sets it up. Leave it out for a pin that comes out of reset in analog mode. |
| `fail_safe` | `true` if the pin may carry a voltage while the part has no supply, `false` if the datasheet forbids it or gives the pin a clamp diode to the supply although `abs_max` is in volts |
| `offset_low` | The raised low that an I2C bus buffer drives on the pin, the typical value at the bus's sink current. Only for a side with a static voltage offset, which does not take such a low from another buffer. |
| `lvds_input` | The pin is one line of an LVDS receiver's input. `pair` is the name of the other line's pin, and `termination` is a figure with the resistor that the datasheet asks for between the two. Leave out `termination` if the part has it inside. Each pair gets a `[[part.pin]]` table of its own, for its non-inverting line. |
| `polarity_swap` | `true` if a setting of the part exchanges the pin with the other line of its differential pair |
| `strap` | The pin is read at reset to configure the part, see [Strap pins](https://berc.vhrd.tech/book/part-database/#strap-pins) |
| `dead_battery_rd` | `true` for a Type-C CC pin that shows Rd to the port while the part has no supply, as port protectors with dead battery support do |
| `held_until_powered` | `true` for a reset input that the datasheet wants held until every supply of the part is valid. Leave it out where the datasheet allows a resistor and a capacitor on the reset. |
| `reset_hold` | How long a reset input has to stay low after the supplies are valid: `{ seconds = 25e-3, released_at = 1.9, doc = "..." }`. `released_at` is the highest voltage at which the rising input ends the reset |
| `reset_capacitor` | For a reset input that takes no capacitor straight on the pin: `"behind_resistor"` if the maker wants it on the far side of a series resistor, `"none"` if the input needs an edge that a capacitor makes too slow. Leave it out for every other reset. |
| `spread_clock` | `false` for a clock input whose maker does not allow a clock with spread spectrum |
| `boot_select` | `true` for the chip select that a boot ROM reads its external memory through, on an MCU without flash of its own |
| `external_rectifier` | `true` for the switching pin of a converter that is not synchronous: it needs a rectifier diode outside the part |
| `rmii_ref_clk` | `"in"` or `"out"`: the pin of an Ethernet PHY that takes or gives the 50 MHz reference clock in RMII mode |
| `source_current` | The current that the pin drives into its own network, as a figure without a sign: the reference current of a SET pin, or the charge current of a soft-start or timing pin. `min` and `max` give its spread over temperature |
| `ramp_end` | The voltage that a ramp on such a pin has to reach, in volts |
| `backup_current` | The current that a backup supply pin (VBAT) draws, as a figure, while it alone keeps the part's clock or memory alive. `doc` names the voltage and what stays on |
| `leakage` | The highest leakage current of the pin while it reads or is switched off, in amperes, without a sign. Where the datasheet gives one per temperature range, it is the figure up to 85 °C, and `doc` names the range |
| `leakage_hot` | The same above 85 °C. `doc` names the temperature that it holds up to, such as 125 °C |
| `edge_time_max` | The longest rise or fall time that the datasheet allows at the input, in seconds. Leave it out for an input with hysteresis that takes any edge |
| `edge_rate_max` | The same for a datasheet that gives the input transition rate in ns/V: 20e-9 for 20 ns/V. Only for a figure that holds at every supply voltage |
| `edge_rates` | The same where the figure depends on the supply voltage of the input, one row per voltage range with the lowest first: `[{ from = 1.65, rate = 20e-9 }, { from = 3.0, rate = 10e-9 }]`. `from` is the lowest voltage of the range, and the row holds up to the next one |
| `bus_hold` | The overdrive current of a bus-hold circuit at the input, one row per supply voltage with the lowest first: `[{ supply = 2.7, amps = 300e-6 }, { supply = 3.6, amps = 500e-6 }]`. Use the current that certainly changes the level (IBHLO and IBHHO), the higher of the two, without a sign |
| `adc_reference` | For an input of an ADC IC that measures from ground to its reference: the name of the pin whose voltage is the full scale. Leave it out for an input with a gain, a differential input, and a range other than the reference |
| `random_at_power_up` | `true` for an output whose level after power-up is unknown until firmware loads the part, such as the outputs of a shift register without a reset of its output register |
| `power_up_glitch` | A pulse that the pin drives while the part powers up, with its typical length in seconds: `{ high = true, seconds = 50e-6 }` |
| `active` | The active level of a control or status signal whose name does not show it: `{ level = "low", means = "stop" }`. `means` is `"go"` (enable, power good) or `"stop"` (shutdown, reset, fault). `drives = true` for an output. Checks take the polarity of an enable, shutdown or reset input from it before its name |
| `input_lost` | `"low"` or `"high"`: the level that an output of an isolator takes while the side of its input has no supply, or while the input is open |
| `sink_current` | The highest current that the pin sinks with its low level still at 0.4 V or less, in amperes |
| `current_max` | The absolute maximum of the pin's output current, in amperes, the lower of sink and source |
| `current_source` | `false` if the datasheet says that the pin must not be used as a current source, such as for an LED |
| `output` | How the pin drives its line: `"push_pull"` or `"open_drain"`. Give it where the symbol's pin type often says it wrong or not at all, such as an interrupt output that is push-pull |
| `fault_output` | `true` for an output that tells of a fault of the part under a name that does not say so, such as `DIAG`. `false` for a pin whose name reads like a fault output and that is none |
| `rf_dc` | What the datasheet says of DC at an RF pin: `"blocked"` if the part has the series capacitor inside, `"must_block"` if the pin needs one on the board, `"block_or_zero"` if it needs one or a line held at 0 V, `"supplied"` if the part takes its supply through the pin over a choke and needs a capacitor towards the next part |
| `jtag_level` | `"high"` or `"low"`: the level at which the part's JTAG port works, for a pin that turns the port on or gives its pins another use, such as `JTAGEN`. Give the pin's internal pull in `pull` |
| `jtag_level_if` | What has to be so in the design inside the part for `jtag_level` to count, as it reads after "if": `"JTAG pin sharing is on in the design"`. The drawing does not show it, so `DBG-27` then lists a candidate only |
| `restart` | What the pin does in a restart of the board: `"processor_reset"` for the power-on reset input of a processor, `"watchdog_output"` for an output of its watchdog, `"power_cycle_input"` for a reset input of a power manager that can switch its supplies off and on again, `"watchdog_input"` for its input from the processor's watchdog |
| `flash_port` | The line of a flash controller's port that the pin is: `{ port = "OSPI0", line = "strobe" }`. `line` is `"clock"`, `"strobe"` for the input of the data strobe, or `"loopback_clock"` for the output of a clock that goes back to the strobe pin over the board |

A level has one of three forms: `{ volts = 6.0 }`, `{ of_supply = 0.7 }` for 0.7 × VCC, or `{ above_supply = 0.3 }` for VCC + 0.3 V.

A pin has only one `vih` and one `vil`. If the datasheet gives thresholds that no single form describes over the whole supply range, leave them out.

### Strap pins

`strap` is a table with these keys, all of them optional. `strap = {}` marks a strap whose setting no check reads.

| Key | Meaning |
|---|---|
| `sets` | What the pin sets: `{ phy_address = 0 }` for this bit of an Ethernet PHY's MDIO address, `{ rmii = "high" }` for RMII in place of MII when the pin is read at this level, `{ ref_clk_out = "low" }` for a PHY that gives the RMII reference clock at this level, `{ host_config = "low" }` for a part that waits for a controller to configure it over a bus when the pin is read at this level |
| `led_follows` | `true` if the pin drives an LED after reset, active low when strapped high and active high when strapped low |
| `resistor_with_load` | `true` if the datasheet asks for an external resistor as soon as the pin is connected to a load |
| `wrong` | The level at which a finished board does not start as it should: `{ level = "high", effect = "the flash gets 1.8 V" }`. `effect` ends a sentence. `starts_rom = true` says that this level starts the ROM bootloader. `overridden_by = "EFUSE_NAME"` names the fuse that, once burned, sets the same in place of the pin |
| `windows` | The voltages that a strap of more than two levels is read at, lowest first, as shares of the supply in `supply`: `[{ min = 0.0, max = 0.098 }, { min = 0.14, max = 0.191 }]`. Give the pin's internal pull with its spread in `pull` |

When several pins set `rmii`, the part is in RMII mode if each of them is at its level. The same goes for `host_config`. Give each address bit a `[[part.pin]]` table of its own, with the internal pull in `pull`.

<!-- berc:from-end -->

## Variants and patterns

<!-- berc:from section part-database.md#variants -->

A variant holds the figures that differ for some part numbers of the family, such as the output voltage that the suffix selects. Its figures replace those of the entry. A variant may also hold the `pads` of its package, which replace the whole table of the entry. A part whose circuit has parameters gives their values in `values`. A variant may state [`light_load_skips`](https://berc.vhrd.tech/book/part-database/#light-load) for its part numbers. A part that matches a variant also belongs to the entry, so an entry may consist of variants only.

<!-- berc:from-end -->

<!-- berc:from section part-database.md#patterns -->

`match` lists patterns that are compared with the whole part number, ignoring case.

| Pattern | Matches |
|---|---|
| `EX100` | This part number only |
| `EX100*` | Any or no characters after `EX100` |
| `EX10?` | One character after `EX10` |
| `EX1[05]0*` | `EX100` or `EX150`, then any or no characters |

A pattern starts with at least three literal characters and contains no spaces.

Several makers sell parts under the same short name, such as 2N7002, with different ratings. Match these by the suffix that the maker uses (`2N7002-7*`), never by the short name alone.

<!-- berc:from-end -->

Every table an entry can have: https://berc.vhrd.tech/part-database/
