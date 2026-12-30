# `DBG-24` No storage for reset cause and crash logs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | judgement, depends on netlist (candidates: no FRAM/EEPROM, no backup supply |

**Data it needs:** graph, part classes, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The memories and card sockets of the board, and the backup supply pin (VBAT) of its MCUs.

**What it catches.** A design with no place to keep a crash record across a reset or power cycle: no backup registers kept alive, no FRAM or EEPROM, no flash pages set aside.

**Why it matters.** A field unit that resets once a day leaves nothing to look at unless the firmware writes the reset cause, the faulting address and a few words of context somewhere that survives. Most MCUs have reset-cause flags and a few backup registers kept alive while VBAT or VDD stays up; a power cycle needs FRAM, EEPROM or reserved flash. The schematic decides which are available: VBAT wired or not, a small FRAM on the I2C bus or not.

**Example.** A motor controller that browns out and resets in the field: without a stored reset cause, support cannot tell a brown-out from a watchdog from a hard fault.

**How to check.** better_erc lists the MCUs whose VBAT is on their main supply, on a board without an EEPROM, FRAM, flash or card socket, as candidates. An MCU without a VBAT pin is not judged. One that a battery feeds with no switch or regulator between is left out, because the battery keeps its backup registers. The rest is a judgement on the firmware plan: pages of the MCU's own flash can hold the log, and no schematic shows them.

**Fix.** Keep VBAT or the backup domain powered, add a small FRAM/EEPROM where a log must survive power cycles, and reserve flash pages for it.

**References.** AN4989 §6 (exception handling: where the faulting state comes from); the MCU's reference manual (reset and backup domain).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-24` reports on it.

### `dbg-24_no_log_storage`

<div class="berc-sheet" markdown>
![The test schematic dbg-24_no_log_storage](../../assets/schematics/dbg-24_no_log_storage.svg#only-light){ width="1092" }
![The test schematic dbg-24_no_log_storage](../../assets/schematics/dbg-24_no_log_storage-dark.svg#only-dark){ width="1092" }
</div>

```text
  suggestion DBG-24 #8dq    the board has no EEPROM, FRAM, flash or card, and U1.3 (VBAT) is on the main supply, so the backup registers do not outlast a power cycle: only memory inside U1 can keep a reset cause or a crash log
                            part U1
                            related: pin U1.3
                            fix: flash pages reserved for the log in the firmware plan, a small FRAM or EEPROM, or a cell or capacitor on VBAT
```

DBG-24 also fires on the test schematics of other checks: `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-4_crystal_pin_loads`, `dbg-6_free_adc_pin`, `dbg-6_unmeasured_rails`, `err-1_mcu_errata`, `err-1_mii_series_resistors`, `i2c-12_smbus_devices`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `short-3_branches`.

<!-- berc:generated-end -->
