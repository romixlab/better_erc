# The part database

The part database holds facts from datasheets for each part: supply ranges, absolute maximum ratings, thresholds, and the capacitors and resistors that a pin requires. A check that compares a circuit with a datasheet limit reads the limit here, so no part number and no limit is written in a check. This page is for anyone who adds a part, to better_erc or to one project.

The database is a set of TOML files, one for each part family, in [`erc_parts/parts`](https://github.com/romixlab/better_erc/tree/main/erc_parts/parts). They are sorted into one directory for each maker and embedded in the program. A project adds its own parts in the directory `parts/` beside its project file.

## An entry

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

A transistor has its polarity in front: `"N-channel MOSFET"`, `"P-channel MOSFET"`, `"NPN BJT"` or `"PNP BJT"`. Leave the class out for a part with one of each. [LIB-11](checks/lib/lib-11.md) compares it with the symbol.

All values are in SI base units: volts, amperes, farads, ohms, hertz, seconds, metres. Ratings of P-channel MOSFETs are magnitudes, without a sign.

### The source of each value

Every `doc` starts with an ID from `[docs]`, followed by the table, section or page. Page numbers count the pages of the PDF file. A condition that changes the meaning of the value, such as a temperature or a pulse shape, goes at the end.

A value that the datasheet does not state is left out. A check that needs it then reports nothing for the part.

## Figures

`[part.figures]` holds the values that belong to the part as a whole. A figure has `min`, `typ` and `max`, as many as the datasheet gives. For some keys one of them is always required, because checks read the limit there.

| Key | Unit | Required | Meaning |
|---|---|---|---|
| `adc_bits` | | | The resolution of an ADC, in bits, as `typ`: 12 for a 12-bit ADC |
| `adc_error` | | `max` | The total unadjusted error of an ADC over its supply and temperature range, as a fraction of its full scale: 7.5 LSB at 12 bits is 1.83e-3. Leave it out for an ADC whose datasheet gives gain and offset errors instead, as `gain_error` and `offset_voltage` |
| `adc_gain_max` | | `max` | The highest gain of the programmable amplifier in front of an ADC: 128 for a gain of 1 to 128. Leave it out for an ADC without one |
| `adc_in_max` | V | `max` | The absolute maximum of an MCU pin that its ADC reads, which can be lower than that of the digital input |
| `adc_noise` | V | | The RMS noise of an ADC at a gain of 1, referred to its input. `min` is the noise at the quietest data rate and `max` that at the loudest |
| `adc_noise_low_frequency` | V | | An ADC's input-referred noise from 0.1 Hz to 10 Hz, as an RMS value. Without a figure for that band, use the one of the lowest data rate that covers it, and name the rate and the gain in `doc` |
| `adc_sample_cap` | F | | The sampling capacitance of an MCU's ADC |
| `adc_source_ohms` | Ω | `max` | The highest source resistance that an MCU's ADC converts at 12 bits, with its longest sampling time. Where silicon revisions differ, the lowest, with the revision in `doc` |
| `ambient_range` | °C | | The ambient temperatures that a part is specified for, as `min` and `max`. Leave it out if the datasheet limits only the junction |
| `body_length` | m | | The longer side of the body seen from above, without leads, from the mechanical drawing: `min` and `max` in metres, 2.8e-3 for 2.8 mm. Needed where the package name does not state the size, as for SOT-23 |
| `body_width` | m | | The shorter side of the same body |
| `bus_short_current` | A | `max` | The highest steady current that a CAN or RS-485 transceiver drives into a bus line shorted to a supply (IOS), as a magnitude. For CAN, the figure of the dominant state |
| `cap_load` | F | | A crystal's specified load capacitance |
| `cap_load_max` | F | `max` | The load capacitance that an amplifier's output is stable with |
| `cap_shunt` | F | `max` | A crystal's shunt capacitance C0 |
| `cc_capacitance` | F | | The capacitance that a port protector or a Type-C controller puts on one CC line, to ground |
| `clamp_current` | A | `max` | The pulse current that `clamp_voltage` is given at |
| `clamp_pulse` | s | `max` | The time that this pulse takes to fall to half its peak: 0.001 for a 10/1000 µs pulse |
| `clamp_voltage` | V | `max` | The clamping voltage of a transient voltage suppressor (TVS) at its rated pulse current |
| `clock_error_can` | | `max` | The frequency error of the best internal clock that an MCU can run CAN from, as a fraction (0.02 for 2 %) |
| `clock_error_max` | | `max` | The largest frequency error of the clock that a part may be given, with tolerance, drift over temperature and ageing together, as a fraction: 40e-6 for ±40 ppm |
| `clock_error_usb` | | `max` | The same for USB. Left out for an MCU that trims an internal clock by the USB frames, unless its datasheet states the trimmed error |
| `clock_tolerance_max` | | `max` | The same for the crystal at 25 °C alone, for a datasheet that limits only that |
| `contact_current` | A | `max` | The current that one contact of a connector is rated for. Where the datasheet gives several ratings by the number of loaded contacts, the one for all contacts of the part |
| `contact_current_min` | A | `min` | The smallest current that a relay contact switches reliably. A maker who states one pair of a voltage and a current means both, see `contact_voltage_min` |
| `contact_switch_current` | A | `max` | The largest current that a relay contact may switch, at any voltage |
| `contact_switch_power` | W | `max` | The largest power that a relay contact may switch at DC, with a resistive load |
| `contact_switch_voltage` | V | `max` | The largest DC voltage that a relay contact may switch |
| `contact_voltage_min` | V | `min` | The smallest voltage that a relay contact switches reliably |
| `core_flux_per_amp` | T/A | | The flux swing in the core of a power inductor for each ampere of ripple, both from peak to peak. A data sheet that gives a K-factor in gauss has it as K · L · 10⁻⁴ |
| `core_loss` | W | | The core loss of a power inductor at 1 MHz and a flux swing of 0.1 T from peak to peak |
| `core_loss_b_exp` | | | The power of the flux swing that the core loss grows with: the slope of the lines in a graph of loss over flux |
| `core_loss_f_exp` | | | The power of the frequency that the core loss grows with |
| `ctr` | | `min` | An optocoupler's current transfer ratio, output current over LED current: 0.5 for 50 %. `doc` names the LED current it is given at |
| `dac_load_cap` | F | `max` | The capacitance that a DAC's output is stable with while its output buffer is on |
| `dac_load_ohms` | Ω | `min` | The lowest load resistance that a DAC's output drives with its output buffer on. If the limits to ground and to the supply differ, the lower one |
| `dac_out_ohms` | Ω | `max` | The output resistance of a DAC with its output buffer off. Leave it out for a DAC whose buffer is always on |
| `data_rate_max` | bit/s | `max` | The highest bit rate that a bus transceiver is specified for: 5e6 for a CAN FD transceiver with timing for 5 Mbit/s in the data phase, 1e6 for a classic CAN one |
| `dropout` | V | | A linear regulator's dropout voltage at full load |
| `duty_max` | | `max` | The highest duty cycle that a converter reaches, as a fraction |
| `enable_hysteresis` | V | | How far the enable of a converter has to fall below the level that turned it on before it turns off: the rising threshold less the falling one |
| `esr` | Ω | `max` | A crystal's equivalent series resistance |
| `feedback_bias` | A | | The current into a regulator's feedback pin, as a magnitude |
| `feedback_bottom` | Ω | | The recommended resistor from the feedback pin to ground |
| `feedback_top` | Ω | | The recommended resistor from the output to the feedback pin |
| `flash_in_package` | B | | The flash memory in an MCU's package, for a family that also has parts without one |
| `forward_current_max` | A | `max` | The continuous or average forward current that a diode or an LED is rated for, per diode in an array |
| `forward_voltage` | V | | The forward voltage of a diode or an LED |
| `frequency` | Hz | | A converter's switching frequency |
| `frequency_ageing` | | `max` | How far a crystal's frequency moves in its first year, as a fraction |
| `frequency_in` | Hz | | The crystal frequencies that an oscillator accepts |
| `frequency_resistor` | Hz·Ω | | The switching frequency times the resistor that sets it: 2e10 for 100 kΩ at 200 kHz |
| `frequency_stability` | | `max` | How far a crystal's frequency moves over its temperature range, as a fraction |
| `frequency_tolerance` | | `max` | How far off a crystal's frequency is at 25 °C, as a fraction: 30e-6 for ±30 ppm |
| `fuse_rerating_70` | | | What a one-time fuse carries at an ambient of 70 °C, as a fraction of what it carries at 25 °C, from the text or the temperature rerating curve: 0.8. Leave out the 25 % that a fuse stays below its rating at any temperature |
| `gain` | | | The gain of a fixed-gain amplifier, in volts per volt |
| `gain_bandwidth` | Hz |  | The gain-bandwidth product of an op-amp: 1e6 for 1 MHz. Most datasheets give only a typical value, as `typ`. A guaranteed lowest one is `min`. Name the supply voltage and the load in `doc` |
| `gain_drift` | 1/K | | How far the gain of an amplifier or an ADC moves per kelvin, as a fraction: 20e-6 for 20 ppm/°C |
| `gain_error` | | | How far the gain of a fixed-gain amplifier or an ADC is off, as a fraction: 0.01 for ±1 %. Leave out an error that includes the internal reference of an ADC |
| `gate_charge` | C | | A MOSFET's total gate charge at the lowest gate voltage that the datasheet gives it for: 48e-9 for 48 nC. Name the gate voltage in `doc` |
| `gate_current` | A | | The current that the charge pump of a driver gives the gate of a MOSFET to turn it on, for a controller whose datasheet states it: an ideal-diode or hot-swap controller |
| `gate_drive` | V | | The gate-source voltage that such a driver holds the MOSFET on with |
| `gate_uvlo` | V | | The supply voltage of a gate driver below which it may hold its outputs off: the falling threshold of its undervoltage lockout, of the driver's supply or the bootstrap supply, whichever is lower. `min` only where the datasheet gives the lowest falling threshold. Else `typ`, the typical rising threshold less the typical hysteresis |
| `hold_current` | A | `max` | The current that a resettable fuse (PTC) carries without tripping at 20 to 25 °C |
| `hold_current_85` | A | `max` | The same at 85 °C, from the derating table |
| `i2c_timeout` | s | | How long SCL may stay low before an SMBus or I2C part resets its bus interface: 25e-3 as `min` and 35e-3 as `max` for an SMBus device. Leave it out for a part that waits without a limit |
| `in_footroom` | V | `max` | How far above its negative supply the input common-mode range of an op-amp begins, over temperature: 0 if the range includes that supply, -0.1 if it begins 100 mV below it |
| `in_headroom` | V | `max` | How far below its positive supply the input common-mode range of an op-amp ends, over temperature: 2.0 for VCC - 2 V, -0.1 for a range that ends 100 mV above the supply |
| `inductance` | H | | The recommended inductor of a converter |
| `injection_current` | A | `max` | The current that may flow through the clamp diode of one input into the supply |
| `injection_current_total` | A | `max` | The highest sum of the currents through the clamp diodes of all inputs of a part |
| `input_cap_effective` | F | | The capacitance that a converter needs at its supply input after DC bias, tolerance and temperature have taken their share, if the datasheet asks for an effective value |
| `io_sink_total` | A | `max` | The absolute maximum of the current that all pins of a part sink together, or that may flow out of its ground pins |
| `io_source_total` | A | `max` | The absolute maximum of the current that all pins of a part source together, or that may flow into its supply pins |
| `iout_max` | A | `max` | The rated output current of a regulator or a switch |
| `isolation_dc` | V | `max` | The DC voltage that the isolation barrier of a part withstands for one minute, if the datasheet gives no RMS voltage |
| `isolation_rms` | V | `max` | The RMS voltage that the isolation barrier of a part withstands for one minute (VISO). Do not use the higher voltage of a one-second production test |
| `isolation_working_rms` | V | `max` | The RMS voltage that may stand across the isolation barrier of a part all its life (VIOWM) |
| `junction_max` | °C | `max` | A regulator's or MOSFET's highest junction temperature |
| `led_trigger_current` | A | `max` | The LED current that certainly turns on the output of a photorelay, or of an optocoupler with a logic output |
| `line_capacitance` | F | | The capacitance that a TVS or an ESD array puts on one line, to ground |
| `load_min` | | `max` | The least load that a converter without feedback from its output needs to hold its voltage, as a fraction of its full output: 0.1 for 10 %. Left out for a converter that regulates without a load |
| `loss_rise_40k` | W | | The total loss, of the core and the winding, that heats a power inductor by 40 K |
| `low_speed_cap_load` | F | `max` | The highest load capacitance of a 32.768 kHz crystal that an MCU's low-speed oscillator drives |
| `low_speed_esr` | Ω | `max` | The highest series resistance of a 32.768 kHz crystal that an MCU's low-speed oscillator drives |
| `low_speed_gm_crit` | S | `max` | The highest critical gain, in A/V, of a 32.768 kHz crystal that an MCU's low-speed oscillator drives. With several drive levels, `min` is the figure of the lowest and `max` that of the highest |
| `luminous_current` | A | | The forward current that `luminous_intensity` is given at, as `typ` |
| `luminous_intensity` | cd | | The luminous intensity of an LED on its axis: 0.25 for 250 mcd |
| `melting_i2t` | A²s | | The melting integral (I²t) of a one-time fuse, for a pulse so short that no heat leaves the element. The nominal value is `typ` |
| `offset_voltage` | V | `max` | The largest input offset voltage of an op-amp, as a magnitude: 2e-3 for ±2 mV. Use the limit over temperature if the datasheet gives one, and name the temperature in `doc`. A typical value alone is no limit, so leave the key out then |
| `memory_size` | B | | What a memory part holds, as `typ`: 33554432 for 256 Mbit |
| `noise_low_frequency` | V | | The input noise of an amplifier from 0.1 Hz to 10 Hz, from peak to peak: 4.7e-6 for 4.7 µVpp. Most datasheets give only `typ` |
| `offset_drift` | V/K | | How far the input offset voltage of an amplifier or an ADC moves per kelvin, as a magnitude: 1e-6 for 1 µV/°C |
| `offset_voltage` | V | `max` | The largest input offset voltage of an op-amp, a current-sense amplifier or an ADC, as a magnitude: 2e-3 for ±2 mV. Use the limit over temperature if the datasheet gives one, and name the temperature in `doc`. A typical value alone is no limit, so leave the key out then |
| `on_resistance` | Ω | `max` | The highest resistance of a load switch between its input and its output, over temperature |
| `on_time_min` | s | | The shortest on-time of a converter's switch |
| `osc_gm` | S | `min` | The lowest transconductance, in A/V, of the main crystal oscillator of an MCU, for a datasheet that does not give `osc_gm_crit` |
| `osc_gm_crit` | S | `max` | The highest critical gain, in A/V, of a crystal that the main oscillator of an MCU starts (Gm_crit_max; some datasheets call it Gm, "maximum critical crystal transconductance") |
| `osc_series_resistor` | Ω | | The resistor that the maker asks for between the output of the main oscillator and the crystal, so that the crystal is not overdriven, as `typ`. `doc` names the supply voltage it is meant for |
| `out_footroom` | V | `max` | How far above its negative supply an amplifier's output stops. Name the load in `doc` |
| `out_headroom` | V | `max` | How far below its positive supply an amplifier's output stops |
| `output_cap` | F | | The output capacitance that a regulator is stable with |
| `output_cap_effective` | F | | The capacitance that a regulator needs at its output after DC bias, tolerance and temperature have taken their share, if the datasheet asks for an effective value. `output_cap` is the nominal one |
| `output_discharge` | Ω | | The resistance that a load switch or a regulator puts from its output to ground while it is off. Leave it out for a part without a discharge |
| `output_esr` | Ω | | The equivalent series resistance (ESR) that the output capacitor of a regulator needs (`min`) or allows (`max`) |
| `output_volts_i2c` | V | | The output voltages, from `min` to `max`, that a regulator can be set to over I2C while it runs. Leave it out for a part whose I2C only reads values or whose output stays at the voltage of its resistors |
| `phy_address_reserved` | | | The MDIO address, as `typ`, that an Ethernet PHY gives a special meaning when strapped to it: broadcast, or isolation from the MAC |
| `power_max` | W | `max` | The power that a zener is rated to dissipate at 25 °C |
| `power_off_volts` | V | `max` | The voltage that the supply of a part has to fall below, so that the next power-on resets the part for certain. If the datasheet asks for a margin below the power-on reset threshold, subtract it from the lowest threshold |
| `rds_on` | Ω | `max` | The highest on-resistance of a MOSFET at 25 °C and at the gate voltage `rds_on_vgs` |
| `rds_on_10v` | Ω | `max` | The same at a gate voltage of 10 V |
| `rds_on_4v5` | Ω | `max` | The same at a gate voltage of 4.5 V. Leave it out if `rds_on_vgs` is 4.5 V |
| `rds_on_vgs` | V | `min` | The lowest gate voltage at which the on-resistance is specified |
| `receiver_threshold` | V | `max` | The differential input voltage above which a bus receiver certainly reads high: below 0 V for an RS-485 receiver that is fail-safe on an idle bus |
| `ref_ohms` | Ω | | The resistance between an amplifier's reference pin and each of its inputs |
| `ref_source_ohms` | Ω | `max` | The highest source resistance that the datasheet allows at an amplifier's reference pin |
| `reference_drift` | 1/K | | How far the output of a voltage reference moves per kelvin, as a fraction: 8e-6 for 8 ppm/°C |
| `reference_error` | | `max` | The initial accuracy of a voltage reference at 25 °C, as a fraction: 1e-3 for ±0.1 % |
| `reference_noise` | | | The noise of a voltage reference from 0.1 Hz to 10 Hz, from peak to peak, as a fraction of its output: 3e-6 for 3 µVpp/V |
| `reference_voltage` | V | | The output of a voltage reference, usually a figure of a variant |
| `reset_delay` | s | | How long an MCU holds itself in reset after its supply has risen: 250e-6 for 250 µs. The pins that select the boot memory are read after it |
| `reset_threshold` | V | | The falling voltage at which a supply supervisor asserts its output, over temperature: usually a figure of a variant. For a part with a `sense` pin, the voltage at that pin |
| `reverse_leakage` | A | `max` | The highest reverse leakage current of a zener or a TVS, at the voltage `reverse_leakage_volts`. Name the temperature in `doc` |
| `reverse_leakage_volts` | V | `max` | The reverse voltage that `reverse_leakage` is given at. Leave it out for a TVS whose leakage is given at its `standoff` voltage |
| `reverse_recovery` | s | | A diode's reverse recovery time |
| `reverse_voltage_max` | V | `max` | The reverse voltage that a diode or an LED is rated for: the DC rating if the datasheet also gives a higher peak rating |
| `ripple_ratio` | | | The recommended peak-to-peak ripple current of the inductor, as a fraction of `iout_max` |
| `rise_time` | s | | How long the edge of a clock part's output takes, as `typ`: 1e-9 for 1 ns. Name the thresholds and the supply voltage in `doc`, such as 20 % to 80 % at 3.3 V. [LAY-43](checks/lay/lay-43.md), [LAY-44](checks/lay/lay-44.md), and [LAY-45](checks/lay/lay-45.md) compare track lengths with it |
| `soft_start_time` | s | | The time that a regulator takes to raise its output at start-up: 1e-3 for 1 ms. Leave it out if a capacitor on the board sets it |
| `sparkover` | V | `min` | The voltage at which a gas discharge tube fires when the voltage rises slowly (100 V/s): the DC sparkover voltage with its tolerance |
| `standoff` | V | `max` | The reverse stand-off voltage of a TVS |
| `stray_inductance` | H | | The stray (leakage) inductance of a common-mode choke, which is in series with the differential signal |
| `supply_current` | A |  | The current that an IC takes while it runs, through all its supply pins together and without what its outputs drive. For a converter, its own current without a load. The typical value is `typ`, the guaranteed highest one `max`. Name the supply voltage, the clock and the temperature in `doc` |
| `supply_current_sleep` | A |  | The same while the part sleeps, stands by or is shut down. Name the mode in `doc`; with several modes, take the one that the part is meant to wait in |
| `switch_current_max` | A | `max` | The continuous drain or collector current that a transistor is rated for, as a magnitude: the highest steady-state figure at 25 °C if the datasheet gives several, with its condition in `doc` |
| `switch_limit` | A | | The current at which a converter turns its own switch off in each cycle, at 25 °C or over temperature as the datasheet gives it. Leave it out for a controller, whose sense resistor sets the limit |
| `switch_ohms_high` | Ω | | The on-resistance at 25 °C of the switch that a converter has inside between its switch node and the higher voltage: the input of a buck, the output of a boost. Leave it out for a controller and where a diode does this |
| `switch_ohms_low` | Ω | | The same of the switch to ground |
| `theta_ja` | °C/W | `max` | The thermal resistance from junction to ambient of a regulator or MOSFET in its package, usually a figure of a variant. `doc` names the package and the board it was measured on |
| `tripped_ohms` | Ω | `max` | The highest resistance of a resettable fuse after it has tripped once and cooled down (R1max) |
| `ts_resistor` | Ω | | The fixed resistor to ground that replaces the thermistor on a charger's temperature input (TS), as `typ`. `min` and `max`: the resistances that the charger still reads as a battery in its temperature range |
| `unit_load` | | `max` | The load that an RS-485 transceiver puts on the bus, in unit loads: 0.125 for a 1/8 UL part |
| `usb_pull_up` | Ω | | The external D+ pull-up that a USB 2.0 device needs, as `typ`: 0 if the part has one built in |
| `usb_rate` | bit/s | `max` | The highest bit rate that a USB 2.0 transceiver signals at: 480e6 for one with high speed, 12e6 for one with full speed only |
| `usb_series_resistor` | Ω | | The resistor that a USB 2.0 transceiver needs in series with D+ and with D-, as `typ`: 0 if the datasheet says that none is needed |
| `uvlo` | V | `max` | The falling input voltage at which the undervoltage lockout (UVLO) of a converter turns it off |
| `uvlo_hysteresis` | V | | How far the input has to rise above `uvlo` before the lockout turns the converter on again |
| `varistor_voltage` | V | `min` | A varistor's voltage at 1 mA, with its tolerance |
| `vds_max` | V | `max` | A MOSFET's drain-source rating |
| `vfb` | V | | A regulator's feedback reference |
| `vgs_max` | V | `max` | A MOSFET's gate-source rating |
| `vgs_reverse_max` | V | `max` | A MOSFET's gate-source rating against the direction that turns it on, as a magnitude. State it only where it is smaller than `vgs_max`, as on many SiC and GaN transistors |
| `vgs_th` | V | | A MOSFET's gate threshold |
| `vin` | V | | The recommended supply range |
| `vin_abs_max` | V | `max` | The absolute maximum of the supply input |
| `vout` | V | | The output voltage of a fixed regulator |
| `zener_voltage` | V | | The voltage of a zener at its test current |

For a part with several supplies that have different limits, describe each supply as a pin instead of using `vin`.

## Pins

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
| `strap` | The pin is read at reset to configure the part, see [Strap pins](#strap-pins) |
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

## Pin names of the pads

Some symbols leave their pins unnamed, as the gates of a logic library often do. `[part.pads]` gives each pad its name in the datasheet, so that the checks can find the pin and read its `[[part.pin]]` table. A name that the symbol gives always stays. For a transistor, a diode or a shunt reference, [LIB-11](checks/lib/lib-11.md) compares the symbol's names with these.

```toml
[part.pads]
names = { 1 = "~{OE}", 2 = "A", 4 = "Y" }
doc = "DS1234 p. 3"
```

Write an active-low pin with its overbar, `~{OE}`. Leave out a pad that has another name in another package, or give that package a [variant](#variants) with a `pads` table of its own.

## I2C address

`[part.i2c]` gives the 7-bit address that the part answers to on its SCL and SDA pins. Give it for a part that is always a target on the bus, not for one that a strap can also make a controller.

```toml
[part.i2c]
address = 0x48
doc = "DS5678 table 4 p. 12"

[[part.i2c.strap]]
pin = "A0"
low = 0
high = 1
sda = 2
scl = 3
```

| Key | Meaning |
|---|---|
| `address` | The address without the read/write bit, with every strap pin adding nothing |
| `count` | How many addresses in a row the part answers to, 1 if left out. Some EEPROMs use the lowest address bits to select a block. |
| `shared` | Addresses that every part of the type also answers to as delivered, such as a group call |
| `channels` | The buses that a multiplexer or switch connects to its own. `pins` lists the SCL and SDA pin of each channel, and `together` is `true` if several channels can be on at the same time. It has a `doc` of its own. |
| `stretches` | Whether the part holds SCL low to make the controller wait (clock stretching): `{ is = true, doc = "..." }` |

Each `[[part.i2c.strap]]` table describes one address pin. `pin` is its name, and the other keys give what each connection adds to the address:

- `low` and `high`: the pin at ground, or at the supply
- `open`: the pin not connected
- `sda` and `scl`: the pin connected to the part's own SDA or SCL
- `resistors`: a list such as `[{ ohms = 14300.0, adds = 1 }]` for a pin that is read by its resistor to ground

Leave out a connection that the datasheet does not list. The address is the sum of `address` and what each pin adds. If the datasheet's table is not such a sum, leave out `[part.i2c]`.

## Joined pads of a switch

`[part.joined_pads]` names the pads of a switch or button that are one contact inside it, whether it is pressed or not. A tactile switch with four legs has two such pairs.

```toml
[part.joined_pads]
groups = [["1", "2"], ["3", "4"]]
doc = "DS2345 p. 4, internal connections"
```

Pads are numbered as in the datasheet's drawing. Leave out a pad that is joined to no other.

## Card detect switch

`[part.card_detect]` tells how a memory card socket signals an inserted card.

```toml
[part.card_detect]
closes_to = "shell"
pads = 2
doc = "DS9012 p. 1"
```

| Key | Meaning |
|---|---|
| `closes_to` | `"shell"` if the detect contact closes to the socket's metal shell, `"contact"` if the switch lies between two contacts of its own |
| `pads` | How many solder pads the one contact of a switch to the shell has, 1 if left out |
| `closed_with_card` | `true` if the switch is closed with a card in the socket and open without one, `false` for the reverse. Leave it out if the drawing does not say |

## Radio modules

`[part.radio]` tells where the RF signal of a radio module goes. Modules of one family often share a symbol and a footprint and differ only here, so give each part number an entry of its own.

```toml
[part.radio]
antenna = "onboard"
ports = ["ANT"]
doc = "DS3456 section 1.4 p. 7"
```

| Key | Meaning |
|---|---|
| `antenna` | `"onboard"` for an antenna on the module, `"connector"` for a coaxial connector on the module, `"pin"` for an RF pin that needs an antenna on the board |
| `ports` | The names of the RF pins. For a module with its own antenna or connector, the pins that carry RF on another variant of the family or that the datasheet does not allow for an external antenna |

## Ethernet PHYs

`[part.ethernet_phy]` describes the line and MAC sides of an Ethernet PHY. Its strap pins belong in `[[part.pin]]` tables.

```toml
[part.ethernet_phy]
lines = ["TXP", "TXN", "RXP", "RXN"]
centre_taps = "supply"
series_outputs = ["RX_CLK", "RXD_0", "RXD_1"]
series_resistor = { typ = 50.0, doc = "DS4567 section 5.1 p. 20" }
doc = "DS4567 figure 7 p. 31"
```

| Key | Meaning |
|---|---|
| `lines` | The names of the pins of the twisted pairs: the positive line of each pair, then its negative one. The pairs are in the order of the jack's contacts 1/2, 3/6, 4/5 and 7/8 |
| `centre_taps` | Where the datasheet connects the transformer's centre taps on the PHY's side: `"supply"` for a PHY whose line drivers get their bias from the analog supply, `"capacitors"` for one that wants each tap on a capacitor of its own to ground |
| `series_outputs`, `series_resistor` | The outputs to the MAC that the datasheet recommends a series resistor at, and its value. Give both or neither |
| `tap_supply` | The supply for the centre taps of a PHY with `centre_taps = "supply"`: `pins` names the PHY's analog supply pins, whose rail the taps may be on, and `volts` gives the `min` and `max` of any other supply that the datasheet allows |
| `rgmii_tx_delay`, `rgmii_rx_delay` | The delay that the PHY adds to the RGMII clock from the MAC (`GTX_CLK`) and to the one to the MAC (`RX_CLK`), before any register is written |

A delay names the strap pins that select it, the voltages of the strap modes, and one row per setting. `windows` gives the modes in the order of the datasheet, as shares of the supply. List every mode there, also one that a pin does not have. `modes` has a list for each pin of `straps`: the modes that the row holds for, counted from 1. `ns` is the delay in nanoseconds. A PHY with a fixed delay has one row and no straps.

```toml
[part.ethernet_phy.rgmii_rx_delay]
straps = ["GPIO_0"]
windows = [{ min = 0.0, max = 0.1 }, { min = 0.2, max = 0.3 }, { min = 0.7, max = 1.0 }]
delays = [{ modes = [[1]], ns = 2.0 }, { modes = [[2, 3]], ns = 0.0 }]
doc = "DS4567 table 8 p. 44"
```

## Ethernet magnetics

`[part.magnetics]` describes an Ethernet transformer, or a jack with one inside. It names pins by pad number, because several pins often have the same name. The isolation voltage is a figure of the part, `isolation_rms` or `isolation_dc`.

```toml
[part.magnetics]
phy_taps = ["2", "7"]
cable_taps = ["15", "10"]
poe = false
windings = [{ phy = ["1", "3"], cable = ["16", "14"] }, { phy = ["6", "8"], cable = ["11", "9"] }]
doc = "DS5678 schematic p. 1"
```

| Key | Meaning |
|---|---|
| `phy_taps` | The centre taps on the PHY's side |
| `cable_taps` | The centre taps on the cable's side. Leave it out if they have no pads |
| `poe` | `true` if the datasheet rates the part for power over Ethernet |
| `termination` | The pad that the termination inside a jack returns to, `"shell"` if it is the metal shell. Leave it out if the part has no termination inside |
| `windings` | One entry for each pair. `phy` holds its two pads on the PHY's side, the positive line first, and `cable` the pads that these lines lead to. For a jack with the transformer inside, `cable` holds the contacts of the jack, `"1"` to `"8"` |

## Transformers of converters

`[part.transformer]` describes the transformer or coupled inductor of a switching converter.

```toml
[part.transformer]
primary = { min = 36e-6, typ = 40e-6, max = 44e-6, doc = "DS5690 electrical properties p. 1" }
ratio = { typ = 6.0, doc = "DS5690 electrical properties p. 1" }
```

| Key | Meaning |
|---|---|
| `primary` | The inductance of the primary winding, in henries |
| `ratio` | The turns of the primary winding for each turn of the main secondary one: `6.0` for 6:1, `0.5` for 1:2 |

## Flyback converters that sense at the primary

`[part.primary_sense]` describes a flyback converter with its switch inside that measures its output voltage at the primary winding, without an optocoupler. Its shortest on-time is the figure `on_time_min`.

```toml
[part.primary_sense]
feedback = "RFB"
reference = "RREF"
vref = { min = 0.98, typ = 1.0, max = 1.02, doc = "DS5691 p. 3" }
off_time_min = { typ = 350e-9, doc = "DS5691 p. 13" }
peak_min = { min = 0.43, typ = 0.48, max = 0.53, doc = "DS5691 p. 3" }
switch_max = { max = 150.0, doc = "DS5691 p. 2" }
doc = "DS5691 output voltage p. 10"
```

| Key | Meaning |
|---|---|
| `feedback` | The name of the pin with the resistor to the switching node |
| `reference` | The name of the pin with the resistor to ground |
| `vref` | The voltage of the reference pin. The output voltage is `vref` times the feedback resistor over the reference resistor, divided by the turns ratio, less the drop of the rectifier |
| `off_time_min` | The shortest time the switch stays off, in seconds |
| `peak_min` | The lowest peak current of the switch, in amperes |
| `switch_max` | The absolute maximum voltage of the switching node |

## Differential clock outputs

`[part.clock_outputs]` names the differential outputs of a clock generator, buffer or oscillator and the network that they need.

```toml
[part.clock_outputs]
pins = ["CLK0", "CLK0#"]
standard = "hcsl"
doc = "DS6780 output termination p. 3"
```

| Key | Meaning |
|---|---|
| `pins` | The names of the output pins, both lines of each pair |
| `standard` | `"hcsl"` for current sources that need a resistor to ground on each line, `"low_power_hcsl"` for push-pull drivers with the same levels that need none, `"lvpecl"` for emitter followers that need a resistor to a lower voltage on each line |

## Spread spectrum

`[part.spread_spectrum]` describes a clock source that can spread its spectrum.

```toml
[part.spread_spectrum]
setting = { pins = { names = ["SS1", "SS0"], on = [["low", "high"], ["high", "low"]], open = "high" } }
outputs = ["CLK0", "CLK0#"]
doc = "DS6780 table 2 p. 2"
```

| Key | Meaning |
|---|---|
| `setting` | `"always"` for a part that always spreads its clock, `"programmed"` if registers or a memory inside decide, or `pins` with the input pins that decide |
| `pins.names` | The names of these input pins |
| `pins.on` | The levels that turn the spread on, as one list for each such setting, in the order of `names` |
| `pins.open` | What an open pin reads as, if the part has a pull inside |
| `outputs` | The names of the clock outputs that it acts on |
| `match` | The part numbers that it applies to. Leave it out if it applies to the whole entry |

A clock input that takes no such clock has `spread_clock = false` in its [pin table](#pins).

## FPGA clock inputs

`[part.clock_inputs]` tells which pins of an FPGA take a clock from outside. The pin names say it, so the table lists words and not pins. A word is what stands between two separators of a name, and `#` stands for a number.

```toml
[part.clock_inputs]
marks = ["MRCC", "SRCC"]
io = ["IO_"]
other = ["EMCCLK"]
complement = ["L#N"]
required = true
doc = "UG1234 clock inputs p. 30"
```

| Key | Meaning |
|---|---|
| `marks` | The words that mark a clock input |
| `io` | How the names of the user I/O pins begin. Other pins, such as the reference clock inputs of transceivers, are not judged |
| `other` | The words of user I/O pins that take a clock for another use, such as the configuration clock |
| `complement` | The words of the complement line of a pair, which takes no single-ended clock |
| `required` | `true` if the maker requires these pins for a clock, `false` if the tools can also route a clock from other pins |

## GPIO limits

Each `[[part.gpio_limit]]` table names one pin of an MCU or a module that is no plain GPIO.

```toml
[[part.gpio_limit]]
names = ["IO16", "GPIO16"]
limit = "own_memory"
match = ["EX200-N?R2*"]
doc = "DS3456 pin definitions p. 12"
```

| Key | Meaning |
|---|---|
| `names` | The names of this one pin, as the datasheet and common symbols write them |
| `limit` | `"own_memory"` if the flash or PSRAM inside the part is on the pin, `"input_only"` if the pin has no output driver |
| `match` | The part numbers that it applies to. Leave it out if it applies to the whole entry |

## ESD arrays with a supply pin

`[part.rail_clamps]` describes an ESD array that has a diode from each line up to a supply pin.

```toml
[part.rail_clamps]
supply = "VBUS"
lines = ["I/O1", "I/O2"]
doc = "DS4568 functional diagram p. 1"
```

A line above the supply pin feeds the rail there through the diode. Leave the table out for an array whose supply pin has no diode from the lines.

## Crystals that a function needs

Each `[[part.function_clock]]` table describes a function that works with some crystal frequencies only, fewer than the oscillator takes (`frequency_in`).

```toml
[[part.function_clock]]
function = "USB"
frequencies = [12e6, 16e6]
pins = ["HSDM", "HSDP"]
doc = "DS60001527 section 59 p. 1950"
```

| Key | Meaning |
|---|---|
| `function` | The name that a finding gives it |
| `frequencies` | The crystal frequencies it works with, in Hz |
| `pins` | Its pins. It counts as used if one of them is connected. Leave the key out for a function that is always in use |

## PCIe lanes

`[part.pcie_lanes]` gives the highest rate that the PCIe transmitters of a part support, in transfers per second. A transmitter for 8 GT/s needs larger coupling capacitors than one for 5 GT/s.

```toml
[part.pcie_lanes]
rate_max = 8e9
doc = "SPRSP92F section 1 p. 2"
```

Leave the table out for a part whose rate depends on its configuration, such as an FPGA.

## Inputs without a bias of their own

`[part.unbiased_inputs]` lists differential inputs that need a bias from outside when coupling capacitors are in their lines.

```toml
[part.unbiased_inputs]
pairs = [["INP0", "INN0"], ["INP1", "INN1"]]
reference = "VAC_REF"
doc = "SCAS898C section 7.4.2 p. 11"
```

`reference` is the pin that gives the bias voltage. Leave it out if the part has none. Leave the table out for a part that biases its inputs inside, or whose datasheet does not say.

## Clock outputs that wait for software

Each `[[part.late_clock]]` table lists clock outputs that give no clock after reset until software sets them up: the clock output of a processor, or a clock generator sold without a configuration.

```toml
[[part.late_clock]]
outputs = ["CLKOUT0"]
doc = "SPRAD21J p. 56"
```

`match` limits the table to some part numbers of the entry. The clock outputs of an STM32 and of an RP2350 are known from the MCU pin data and need no table.

## PoE powered devices

`[part.powered_device]` describes the interface controller of a device powered over Ethernet.

```toml
[part.powered_device]
inputs = ["VDD", "VSS"]
output = "RTN"
detection = { pin = "DEN", to = "VDD", ohms = { min = 23750.0, max = 26250.0, doc = "DS6789 section 7.3 p. 11" } }
doc = "DS6789 pin functions p. 3"
```

| Key | Meaning |
|---|---|
| `inputs` | The names of the positive and the negative supply pin behind the input rectifier |
| `output` | The name of the pin with the switched negative supply |
| `detection` | The resistor that the power source detects the device by: the pin it is on, the pin at its other end and the allowed values. Leave it out if the resistor is inside the part |
| `classification` | The same for the resistor that sets the power class. Leave it out if the datasheet allows the pin open |
| `classes` | The table of power classes: the `pin` of the resistor, the pin at its other end as `to`, and `rows` |

Each row of `classes` has the `class`, the nominal resistor in `ohms`, and in `watts` the highest power that the device may draw. The class of an open pin has no `ohms`. A class that the datasheet says not to use has no `watts`.

```toml
[part.powered_device.classes]
pin = "RCLASS"
to = "VPORTN"
rows = [{ class = 0, watts = 12.95 }, { class = 1, ohms = 124.0, watts = 3.84 }, { class = 4, ohms = 30.9 }]
doc = "DS6789 table 2 p. 12"
```

## Peripherals that exclude each other

Each `[[part.exclusive]]` table lists peripherals of a microcontroller that share a resource, so that only one of them runs at a time.

```toml
[[part.exclusive]]
peripherals = ["USB", "CAN"]
share = "one 512-byte SRAM"
doc = "RM1234 section 23.2 p. 622"
```

| Key | Meaning |
|---|---|
| `peripherals` | Two or more names, as the vendor's pin data writes them |
| `share` | What they share. Messages use it after the word "share". |

## FPGA configuration pins

Each `[[part.config_pins]]` table gives what the configuration guide of an FPGA wants outside at one or more pins.

| Key | Meaning |
|---|---|
| `pins` | The pin names. A dual-purpose pin of a symbol may carry more before the name, as `GPIOR_158_TEST_N` does before `TEST_N` |
| `pull` | `"up"` or `"down"`: the pull that the guide asks for where nothing drives the pin |
| `open_drain` | `true` if the FPGA drives the pin as an open drain, so that only a resistor takes it high |
| `pull_down_max` | The highest pull-down, in ohms, that the pin reads low with |

`[part.config_modes]` says which levels of the mode pins select which configuration mode. `BOOT-10` compares it with the flash memory on the configuration port.

| Key | Meaning |
|---|---|
| `flash_select` | The chip select of the flash memory that the FPGA loads itself from |
| `open` | `"high"` or `"low"`: the level a mode pin reads with nothing outside |
| `against_open_max` | The highest resistance, in ohms, of a pull that is sure to set the other level than `open`. Without it, or a `pull_down_max` for the pin, only a straight tie counts |

Each `[[part.config_modes.mode]]` table is one mode:

| Key | Meaning |
|---|---|
| `name` | The mode, as the guide calls it |
| `high`, `low` | The mode pins read at that level. Names that symbols use for one pin stand together, as in `CFGMDN0/CFG_0` |
| `flash_data` | The data lines to the flash memory in this mode. Leave the key out for a mode in which a controller sends the configuration |

## FPGA I/O banks

Each `[[part.io_bank]]` table names the general I/O pins that one supply feeds. `LVL-6` looks for free pins with it. Leave out pins with a fixed function only.

| Key | Meaning |
|---|---|
| `supply` | The supply pin of the bank, or of the banks that share it |
| `pins` | Ranges of numbered pins: `{ prefix = "GPIOL_", first = 62, last = 75 }` is `GPIOL_62` to `GPIOL_75` |

## USB hubs

`[part.usb_hub]` names the pins that configure a USB hub, and those of its ports.

| Key | Meaning |
|---|---|
| `upstream` | The data lines to the host |
| `ports` | The data lines of each port, port 1 first |
| `vbus_detect` | The input that watches the VBUS of the host |
| `mode` | The pins that select where the configuration comes from. They have no pull inside. Leave the key out for a hub without them |
| `straps_when_low` | The pin of `mode` that makes the hub read its straps when it is low. Needed beside `non_removable` |
| `non_removable` | The pins that give the number of ports with soldered devices, counted from port 1, as a binary number with its lowest bit first |
| `bus_powered_when_high` | The pin of `mode` that selects bus-powered operation when it is high and self-powered operation when it is low, while the hub reads its straps |
| `lines_high_disable` | `true` if pull-ups on both data lines of a port turn the port off at reset, while the hub reads its straps |
| `charging` | The straps that let a port charge a device: `pins`, one for each port and on when high, `amps`, the current that VBUS of such a port has to give, and `doc` |
| `power_when_high` | The output of each port that is high to turn its VBUS on, port 1 first. Leave it out for a hub whose output has a selectable level |

## ROM bootloader interfaces

Each `[[part.rom_interface]]` table describes one interface that the bootloader in a controller's ROM listens on. `BOOT-6`, `IO-9` and `SER-21` read it.

```toml
[[part.rom_interface]]
name = "USART1"
pins = ["PA9", "PA10"]
drives_high = ["PA9"]
doc = "AN1234 table 5 p. 20"
```

| Key | Meaning |
|---|---|
| `name` | The interface as the document names it |
| `pins` | Its pins. A pin matches if its name has this word in it, such as `PA9/UCPD1_DBCC1` for `PA9`. For a UART give the two data lines only |
| `drives_high` | Those of `pins` that the bootloader drives high while it still looks for a host. Leave out a pin that it only sets up once a host has been found |

## Errata

Each `[[part.erratum]]` table describes one entry of the maker's errata sheet and the circuit that it shows in. Enter only errata that a schematic can show.

```toml
[[part.erratum]]
id = "EX100-E3"
match = ["EX100??T*"]
fixed_in = ["B1"]
when = { switched_high = { pins = ["IO1", "IO2"], pull_down_max = 8200.0 } }
effect = "the input can stay high after the switch opens"
fix = "an external pull-down of 8.2 kΩ or less"
doc = "ER1234 section 2.3 p. 7"
```

| Key | Meaning |
|---|---|
| `id` | The name or section number of the erratum in the errata sheet |
| `match` | The part numbers that it applies to, for an erratum of some packages only. Leave it out if it applies to the whole entry |
| `fixed_in` | The steppings without the fault, as the end of an order code names them |
| `when` | The circuit, see below |
| `effect` | What happens. The message ends with it |
| `fix` | The workaround |
| `by_firmware` | `true` if firmware alone works around it. The finding is then a suggestion |

`when` is one of these:

| Circuit | Meaning |
|---|---|
| `{ switched_high = { pins, pull_down_max } }` | A switch takes one of `pins` to a supply, and no resistor of at most `pull_down_max` ohms takes it back to ground |
| `{ beside_crystal = { crystal, signal } }` | A crystal is on the pins `crystal` while one of the pins `signal` carries a signal |
| `{ bus_without_held_reset = { bus, reset } }` | Another part is on the pins `bus`, and nothing holds the pin `reset` low while the supply rises |
| `"i2c_controller"` | The part is the controller of an I2C bus |
| `{ jtag_without_reset = { reset } }` | One connector carries TMS, TCK, TDI and TDO, while the test reset pin `reset` carries another signal |
| `{ own_reference_beside_signal = { reference, signal } }` | The pin `reference` has capacitors and nothing else on it, so the reference buffer inside the part drives it, while one of the pins `signal` carries a signal |
| `{ backup_supply = { backup, supply, crystal, shared } }` | A crystal is on the pins `crystal`, and the pin `backup` is on the supply of the pins `supply` (`shared = true`) or on another one (`shared = false`) |
| `{ phy_on = { pins } }` | An Ethernet PHY is on one of `pins`, straight or behind a series resistor |

## Gate drivers

`[part.gate_driver]` tells which outputs of a gate driver IC drive a gate, and how its high sides are supplied.

```toml
[part.gate_driver]
outputs = ["HO", "LO"]
on_high = ["HI", "LI"]
doc = "DS7890 table 1 p. 3"

[[part.gate_driver.bootstrap]]
pin = "HB"
switch = "HS"
diode = "external"
doc = "DS7890 section 8.2 p. 13"
```

`on_high` and `on_low` name the inputs that turn an output on while high, and while low. A driver with one of each for the same output, as the UCC27517A with IN+ and IN-, lists both.

Each `[[part.gate_driver.bootstrap]]` table describes one high side that runs from a bootstrap capacitor:

| Key | Meaning |
|---|---|
| `pin` | The supply pin of the high side, such as HB, VB or BOOT |
| `switch` | The pin at the source of the high-side transistor, where the capacitor returns, such as HS or VS |
| `diode` | `"internal"` if the driver has the bootstrap diode inside, `"external"` if the datasheet asks for one on the board |

Do not list this capacitor under `[[part.required]]` as well, or it is reported twice.

## Fuel gauges

`[part.fuel_gauge]` tells where a battery fuel gauge expects its external sense resistor. Leave it out for a gauge that has the resistor inside or works in either lead.

```toml
[part.fuel_gauge]
battery_pin = "SRP"
load_pin = "SRN"
leg = "high_side"
doc = "DS2345 section 6 p. 4"
```

| Key | Meaning |
|---|---|
| `battery_pin` | The sense input at the battery's end of the resistor |
| `load_pin` | The sense input at the other end |
| `leg` | `"high_side"` for a resistor between the battery's positive terminal and the load, `"low_side"` for one between the negative terminal and the ground of the board |

## Current limits set by a resistor

`[part.current_limit]` gives the formula of the current limit that a resistor to ground sets on a load switch, an eFuse or a hot-swap controller.

```toml
[part.current_limit]
pin = "ILIM"
output = "OUT"
min = { amps_at_1k = 28.0, power = 1.08 }
typ = { amps_at_1k = 30.0, power = 1.06 }
sense = { pins = ["CSP", "CSN"], ohms = 0.01 }
range = { min = 1.0, max = 6.0, doc = "DS1234 section 8.2 p. 12" }
resistor = { min = 10e3, max = 210e3, doc = "DS1234 table 6.3 p. 4" }
doc = "DS1234 section 8.2 p. 12"
```

| Key | Meaning |
|---|---|
| `pin` | The pin that the resistor is on |
| `output` | The pin that the limited current leaves by |
| `min`, `typ`, `max` | The formulas of the lowest, the typical and the highest limit: `amps_at_1k` is the limit with 1 kΩ, and it falls with the resistance to the `power`, 1 if left out. Only `typ` is required |
| `sense` | The two sense inputs of a part that measures the current in a resistor on the board, and the resistance that the formula holds for. A smaller resistor raises the limit in proportion |
| `range` | The limits that the datasheet allows, with the sense resistor of the formula |
| `resistor` | The resistors that it allows on the pin |

## Single pulses

`[part.pulse_power]` holds the power that a MOSFET stands in a single pulse, from the graph "Single Pulse Power Rating" of its datasheet.

```toml
[part.pulse_power]
watts = [[1e-3, 27.0], [1e-2, 13.0], [0.1, 4.0], [1.0, 1.8]]
doc = "DS4567 figure 10 p. 4, read from the graph, TA = 25 °C"
```

`watts` lists points of the curve, the shortest pulse first: the length of the pulse in seconds, and the power. Between two points the value is taken from a straight line on logarithmic scales. A longer pulse than the last point gets its power, and a shorter one than the first point is not judged.

## Markings

Each `[[part.marking]]` table gives what is printed on the part, for a package that is too small for the part number.

```toml
[[part.marking]]
match = ["EX100DBV*"]
codes = ["1AB%"]
doc = "DS4567 orderable parts p. 21"
```

`match` lists the order codes that carry the marking, because the code often differs from package to package. Without it, all parts of the entry carry it. `codes` are written as in the datasheet, and `%` stands for a character that tells the factory or the date. A part carries one of the codes. [LAY-19](checks/lay/lay-19.md) looks for them in the assembly drawing.

## 1-Wire devices

`[part.one_wire]` tells what a 1-Wire device takes from the data line when the line is its only supply.

```toml
[part.one_wire]
data = "DQ"
supply = "VDD"
current = 1.5e-3
volts_min = 3.0
doc = "DS6789 table 1 p. 2"
```

| Key | Meaning |
|---|---|
| `data` | The pin on the 1-Wire line |
| `supply` | The pin that is tied to ground when the line supplies the part. Leave it out for a part that has no supply pin |
| `current` | The highest current that the part takes during a conversion or a memory write, in amperes |
| `volts_min` | The lowest voltage of the line at which the part works without another supply |

## Relay coils

Each `[[part.coil]]` table describes one coil of a relay. A relay with a set and a reset coil has two.

```toml
[[part.coil]]
pads = ["1", "12"]
ohms = { min = 160.2, typ = 178.0, max = 195.8, doc = "DS4567 coil data p. 9, 20 °C, ±10 %" }
pick_up = { max = 3.75, doc = "DS4567 coil data p. 9, 20 °C" }
voltage = { max = 5.25, doc = "DS4567 recommended drive p. 10" }
```

`pads` are the pad numbers of the coil's two ends, because relay symbols seldom name their pins. [DRV-9](checks/drv/drv-9.md) looks for the flyback diode on these pads. `ohms` is a figure with the DC resistance of the coil. `pick_up` is optional: its `max` is the voltage at which every relay has pulled in, also called the operating or set voltage. `voltage` is optional too: its `max` is the highest voltage that the datasheet allows or recommends across the coil.

## Relay contacts

Each `[[part.contact]]` table describes one pole of a relay, and each `[[part.contact_load]]` table one load at DC that the contacts are rated to switch.

```toml
[[part.contact]]
common = "1"
normally_open = "3"
normally_closed = "4"
doc = "DS4567 terminal arrangement p. 3"

[[part.contact_load]]
kind = "inductive"
volts = 30.0
amperes = 4.0
doc = "DS4567 ratings p. 1, 4 A at 30 VDC"
```

| Key | Meaning |
|---|---|
| `common` | The pad of the moving contact |
| `normally_open` | The pad that it reaches with the coil on. For a latching relay, after the set pulse |
| `normally_closed` | The pad that it rests on with the coil off. For a latching relay, after the reset pulse. Leave out the one of the two that the relay does not have |
| `kind` | `resistive`, `inductive`, `motor` or `lamp` |
| `volts`, `amperes` | The DC voltage and the current of the rating |

State only ratings at DC: a rating at AC says nothing about DC, where the arc does not go out by itself. The figures `contact_switch_current`, `contact_switch_voltage`, `contact_switch_power`, `contact_current_min` and `contact_voltage_min` of the entry hold for all its contacts. [DRV-25](checks/drv/drv-25.md) compares the loads with them, and [DRV-26](checks/drv/drv-26.md) reads which pads belong to one pole.

## Optocouplers

Each `[[part.optocoupler]]` table describes one channel of an optocoupler, a photorelay or a photo-MOS. The figures `ctr`, `led_trigger_current`, `forward_voltage` and `forward_current_max` of the entry apply to each channel.

```toml
[[part.optocoupler]]
led = ["1", "2"]
transistor = ["4", "3"]
doc = "DS5678 p. 1"
```

| Key | Meaning |
|---|---|
| `led` | The pad numbers of the LED's anode and cathode |
| `transistor` | The pad numbers of the collector and the emitter of a phototransistor output. Leave it out for an output of another kind |

## Direction pins of level translators

Each `[[part.direction]]` table says which direction pins set a group of channels of a level translator. `LVL-12` reads it where a part has fewer direction pins than channels.

```toml
[[part.direction]]
channels = ["A1", "A2", "A3", "A4"]
pins = ["DIR1"]
doc = "DS1234 table 7-1 p. 20"
```

| Key | Meaning |
|---|---|
| `channels` | The names of the channels' pins on side A |
| `pins` | The names of the direction pins. The channels go from A to B while an odd number of them is high |

## Required parts

Each `[[part.required]]` table describes a part that the datasheet requires at a pin.

- `pins` lists the pin names. A part at any one of them meets the requirement, so each pin that needs a part of its own gets its own table.
- `kind` is `"capacitor"`, `"resistor"`, `"inductor"` or `"tie"`. A tie is a direct connection and has no value.
- `to` is the other end: `"ground"`, `"supply"` for any supply, or `{ pin = "SW" }` for another pin of the part.
- `value` is a figure with the allowed values.
- `optional` is `true` if the circuit works without the part. A part of the wrong kind is then reported, but not its value. If the part is absent, [BOM-18](checks/bom/bom-18.md) lists it as a candidate.

### What kind of part

Each `[[part.required.select]]` table after a `[[part.required]]` table states one thing that the datasheet asks of the part beside its value.

```toml
[[part.required]]
pins = ["SET"]
kind = "capacitor"
to = "ground"
optional = true
doc = "DS1234 section 8.4 p. 12"

[[part.required.select]]
param = "dielectric"
any = ["class1", "X7R"]
says = "Use an NP0 or X7R capacitor"
doc = "DS1234 section 8.4 p. 12"
```

| Key | Meaning |
|---|---|
| `param` | A parameter of [passives](part-series.md#the-parameters), such as `technology`, `dielectric`, `esr`, `tolerance`, `tcr`, `termination` or `leakage` |
| `min`, `max` | The bounds of a number, in SI base units. `tolerance` is in percent and `tcr` in ppm/K, both with `max` only. A `leakage` holds at the voltage of the pin and the highest ambient temperature |
| `any`, `not` | The words that the parameter may have, or must not have. For a dielectric, `class1`, `class2` and `class3` stand for all codes of the class. For a technology, `tantalum` and `film` stand for all their kinds |
| `prefer` | `true` if the datasheet recommends the kind and does not ask for it |
| `intent` | A word that `environment` under `[intent]` of the project file lists (`"vibration"`): the selection holds only for a board that states it |
| `says` | The sentence of the datasheet, for the finding |
| `doc` | Where the sentence is |

One table states one parameter. If the datasheet says "a ceramic capacitor, X5R or better", write one for the technology and one for the dielectric.

Only a capacitor or a resistor can have a selection.

The ESR of a regulator's output capacitor belongs in the figure `output_esr`, not here.

## Supplies of unused functions

Each `[[part.unused_supply]]` table says where the supply pins of a function go when the board does not use the function. [SHORT-5](checks/short/short-5.md) reads it.

```toml
[[part.unused_supply]]
function = "USB"
pins = ["VDDA_USB"]
signals = ["USB_DP", "USB_DM"]
to = "ground"
doc = "DS1234 table 5-3 p. 40"
```

| Key | Meaning |
|---|---|
| `function` | The name of the function in a message |
| `pins` | The names of its supply pins |
| `signals` | The names of the pins that are connected only when the function is used |
| `to` | `"supply"` if the pins must be powered all the same, `"ground"`, or `"supply_or_ground"` |
| `match` | The part numbers of the entry that it applies to. Without it, all |

## The output capacitors of a switching regulator

A switching regulator has its output capacitors behind the inductor, at none of its pins. If its loop is made for one kind of capacitor, each `[[part.output_select]]` table states that with the keys of [`[[part.required.select]]`](#what-kind-of-part). Write one only if the datasheet says that the other kinds make the loop unstable or do not work.

```toml
[[part.output_select]]
param = "technology"
any = ["al_wet", "al_polymer", "tantalum"]
says = "Use an electrolytic or a solid tantalum output capacitor"
doc = "DS1234 section 9.1.3 p. 17"
```

## Capacitance under DC bias

A ceramic capacitor of class 2 or 3 loses capacitance with the DC voltage across it. `[part.bias]` states the maker's curve of one capacitor:

```toml
[part.bias]
left = [[0, 1.0], [5, 0.8], [10, 0.45], [25, 0.15]]
doc = "DS1234 DC bias characteristic p. 2"
```

`left` lists points of the curve from 0 V up: the voltage, and the fraction of the nominal capacitance that is left there. Between two points the value is taken from a straight line, so place more of them where the curve bends. Above the last voltage the last fraction stands. A curve holds for one order code, not for a series: parts of the same case, value and rating differ from maker to maker.

## Light load

`light_load_skips` says whether a switching converter leaves out pulses at light load (PFM, burst, power-save or sleep mode), so that its switching frequency falls into the audible band. It is `false` for a part with forced PWM alone. Leave it out if a pin selects the mode. If the order code selects it, the [variants](#variants) state it.

```toml
light_load_skips = { is = true, doc = "DS1234 section 7.4.2 p. 11" }
```

## I2C controllers that do not wait

`i2c_stretch_unsupported` marks a processor whose I2C controller does not wait correctly while a target holds SCL low. [I2C-20](checks/i2c/i2c-20.md) compares it with the `stretches` of the targets on the bus.

```toml
i2c_stretch_unsupported = { is = true, doc = "DS1234 erratum 5 p. 3" }
```

## Supplies that are off

Two keys of a `[[part]]` table say what a converter or a switch passes while it is off. Each has `is`, which is `true` or `false`, and a `doc`. Leave the key out if the datasheet does not say.

- `reverse_blocked`, for a regulator or a load switch: whether no current flows back when the output is held above the input. It is `false` when the body diode of the pass transistor conducts then.
- `load_disconnect`, for a boost converter: whether the output is cut off from the input while the converter is disabled.

```toml
reverse_blocked = { is = false, doc = "DS1234 section 7.1.4 p. 21, body diode of the pass transistor" }
```

Each `[[part.supply_order]]` table describes an order in which the supplies of a part have to come up. `first` lists the supply pins that come first, and `then` those that come up together with them at the earliest.

```toml
[[part.supply_order]]
first = ["VDDA"]
then = ["VDDIO"]
doc = "DS1234 section 5.5 p. 26"
```

`one_way_sense` marks a current-sense amplifier that reads a current in one direction only and has no reference pin to raise its output at no current, so that [ANA-27](checks/ana/ana-27.md) finds it at a shunt that carries current both ways.

```toml
one_way_sense = { is = true, doc = "DS1234 section 8.1 p. 16" }
```

`any_supply_order` marks a part whose datasheet lets its supplies come up in any order, so that [SEQ-1](checks/seq/seq-1.md) does not list it. Leave the key out if the datasheet does not say. It cannot stand beside a `supply_order`.

```toml
any_supply_order = { is = true, doc = "DS1234 section 8.3 p. 15" }
```

## Limits between supplies

Each `[[part.supply_relation]]` table states how two supplies of a part have to stand to each other while the part is powered. `level` is `equal` or `not_below`: the supplies in `pins` are equal to those in `to`, or at least as high. `within` is the difference in volts that the datasheet allows. Leave it out if the datasheet gives no figure. `ramp = true` says that the datasheet wants the relation while the supplies rise and fall too. [SEQ-13](checks/seq/seq-13.md) reads the table, and [SEQ-7](checks/seq/seq-7.md) the relations with `ramp`.

```toml
[[part.supply_relation]]
pins = ["VDDIN"]
level = "equal"
to = ["VDDIO"]
doc = "DS1234 section 7.2 p. 41"
```

Each `[[part.supply_ramp]]` table states how fast supplies may rise, for [SEQ-14](checks/seq/seq-14.md). `rate` is in volts per second: `min` is the slowest rise and `max` the fastest. Convert 18 mV/µs to 18e3, and 20 µs/V as the shortest time to a `max` of 50e3. `match` limits the table to some part numbers of the entry.

```toml
[[part.supply_ramp]]
pins = ["VDDIO", "VDDIN"]
rate = { min = 1.9e3, max = 30e3, doc = "DS1234 table 58-3 p. 1902" }
```

Each `[[part.function_supply]]` table names a function that needs a higher supply than the part itself, for [PIN-18](checks/pin/pin-18.md). `pins` are the signal pins that carry the function, `supplies` the supply pins it needs, and `volts` the lowest voltage as `min`.

```toml
[[part.function_supply]]
function = "USB"
pins = ["HSDP", "HSDM"]
supplies = ["VDDUTMII", "VDDIO"]
volts = { min = 3.0, doc = "DS1234 section 7.2 p. 41" }
```

`[part.output_ramp]` says how fast a load switch raises its output. `open` is the time in seconds per volt with nothing at `pin`, and `per_farad` what each farad there adds: 0.55 µs/V per picofarad is 5.5e5.

```toml
[part.output_ramp]
pin = "CT"
open = 30e-6
per_farad = 5.5e5
doc = "DS1234 equation 3 p. 14"
```

## Supervisors

`[part.supervisor]` describes a supply supervisor, a reset generator or an external watchdog, for [SEQ-11](checks/seq/seq-11.md) and [SEQ-12](checks/seq/seq-12.md). Its threshold is the figure `reset_threshold`.

```toml
[part.supervisor]
outputs = ["RESET"]
watchdog_input = "WDI"
watchdog_off_open = true
doc = "DS1234 table 5-1 p. 4"
```

| Key | Meaning |
|---|---|
| `outputs` | The pins that tell of a low supply or a missed kick |
| `sense` | The pin whose voltage is compared with the threshold. Leave it out for a part that watches its own supply |
| `watchdog_input` | The pin that firmware has to toggle in time |
| `watchdog_off_open` | `true` if the datasheet says that an open watchdog input turns the watchdog off |

## Boot ROM and flash memory

`boot_ends_continuous_read` belongs to a processor that starts from a flash memory outside. It says whether the boot ROM first brings the memory back from continuous read and quad command modes, so that a reset of the processor alone finds it readable. It says nothing of the 4-byte address mode. Leave the key out if the document does not say.

```toml
boot_ends_continuous_read = { is = true, doc = "DS1234 section 5.2 p. 340" }
```

## Precision grades

`[part.precision]` marks a part that its maker sells as a precision part or as the better grade of its family. [ANA-24](checks/ana/ana-24.md) and [ANA-25](checks/ana/ana-25.md) judge only marked parts. Leave it out for the standard grade and for a part whose datasheet claims nothing of the kind.

```toml
[part.precision]
match = ["EX5025I*"]
doc = "DS1234 section 1 p. 1, high grade"
```

`match` lists the part numbers of that grade. Leave it out if every part of the entry is one.

## The circuit inside

A part file can also hold the switches, resistors, and diodes between the pins of a chip, in `[part.circuit]`. The checks then know which pins the chip joins, and when. A circuit replaces the keys that say the same, such as `pull`, `fail_safe`, and `reverse_blocked`, so an entry never holds both, except where the circuit reads the fact only from a figure. [The inside of a chip](part-circuits.md) describes it.

## Variants

A variant holds the figures that differ for some part numbers of the family, such as the output voltage that the suffix selects. Its figures replace those of the entry. A variant may also hold the `pads` of its package, which replace the whole table of the entry. A part whose circuit has parameters gives their values in `values`. A variant may state [`light_load_skips`](#light-load) for its part numbers. A part that matches a variant also belongs to the entry, so an entry may consist of variants only.

## Patterns

`match` lists patterns that are compared with the whole part number, ignoring case.

| Pattern | Matches |
|---|---|
| `EX100` | This part number only |
| `EX100*` | Any or no characters after `EX100` |
| `EX10?` | One character after `EX10` |
| `EX1[05]0*` | `EX100` or `EX150`, then any or no characters |

A pattern starts with at least three literal characters and contains no spaces.

Several makers sell parts under the same short name, such as 2N7002, with different ratings. Match these by the suffix that the maker uses (`2N7002-7*`), never by the short name alone.

## How a part finds its entry

1. better_erc takes the part numbers from the manufacturer part number (MPN) fields of the symbol, such as `Mpn1`, in order.
2. If all MPN fields are empty, it takes the Value field.
3. If the Value contains no digit, it takes the name of the library symbol.

The symbol name is not used when an MPN field is filled, because symbols are often drawn for a similar part.

Some order codes do not name the part: `SC1510-A4` is an RP2350. If no MPN matches an entry, better_erc therefore looks up the Value, provided that it contains a digit. If the symbol names a maker beside an MPN, such as in `Mfg1`, the entry is used only if its `[docs]` name that maker too. Otherwise a second source could get the limits of another maker's part.

The first part number that matches an entry decides. If it matches several entries, the pattern with the most literal characters before its first `*`, `?` or `[` wins. If two patterns are equal in this respect, neither entry is used and an error is reported.

## Parts of one project

Files in the project's `parts/` directory have the same format, and they are added to the embedded files:

- An entry with the name of an embedded entry replaces it completely.
- An entry with a new name is added. It wins over an embedded entry whose pattern is equally long.

Copy the embedded entry first if you want to change only one of its values.

## Errors in a file

An entry with a mistake is not used, and the other entries of the file are. Every mistake is reported with the file and the key:

```text
regulators.toml: part.EX100.figures.vin: `min`, `typ` and `max` out of order
```

The following are mistakes:

- A key, a figure or a document ID that is not known
- A `doc` without a place in the document
- A figure without a value, without its required value, or with its values out of order
- An empty pin name, or `vil` above `vih`
- A key given for the same pin by two `[[part.pin]]` tables
- A class that is not known
- A tie with a value
- An I2C address above 0x7F, or a strap pin that adds nothing for any connection
- A pattern that is not valid, or an entry without any pattern
- Two entries with the same name

## Adding a part

1. Get the current datasheet from the maker.
2. Look for a file of the family in `erc_parts/parts/<maker>/`. Otherwise add one, in lower case.
3. Enter the document in `[docs]`. Read each value in the document, and write its table and page in `doc`.
4. Add a new file to the list in `erc_parts/src/db/embedded.rs`, which is sorted by name.
5. Run `cargo test -p erc_parts db`. The tests report every mistake, patterns of two entries that match equally well, and files that are missing from the list.
