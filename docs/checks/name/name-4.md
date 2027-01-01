# `NAME-4` UART nets not named by both ends

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on netlist (`NET-12` for pins named by port only |

**Missing:** two outputs or two inputs at pins named by their port only, on a net named by both ends.

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** UART pins (by name or `NET-12`), net names.

**What it catches.** UART nets named `TX` and `RX`, or `UART1_TX`, without saying whose TX it is.

**Why it matters.** "TX" is ambiguous: the net from the MCU's TX to the modem's RX can be called `TX` from one side and `RX` from the other. Half of all swapped UARTs start there (`DBG-11`). Naming the net by both ends, `MCU_TX_GPS_RX`, makes a crossed wire visible in the name itself: `MCU_TX_GPS_TX` reads wrong.

**Example.** A sheet with `GPS_TX` and `GPS_RX` labels: on the MCU sheet `GPS_TX` lands on the MCU's TX pin (the designer meant "transmit to the GPS"), on the GPS sheet on the GPS's TX pin (the other designer meant "the GPS's TX"). Both outputs drive one net.

**How to check.** Nets that join UART TX or RX pins and whose name contains `TX` or `RX` without naming both ends; cross-check that a net named `..._TX_..._RX` joins exactly one TX and one RX pin. The data lanes of an Ethernet PHY (`TXD0` on a part with a `TXEN` pin) and the halves of a differential pair (`RX1-` of a USB-C connector) are no UART pins.

On a net where no pin name says UART, an MCU pin named by its port only (`PA9`) counts by the vendor's data (`NET-12`), if it can be only TX or only RX. Its function is the firmware's choice, so such a net is reported only when its name ends with the line (`LOG_TX`, not `TX_LED`), it reaches a connector or another programmable part, and no other IC is on it. Port pins on a net named by both ends are not judged: many UARTs can swap TX and RX in firmware.

**Fix.** Name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`).

**References.** SparkFun serial ("Rules and wiring"); catalogue `MUX-1`, `DBG-11`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-4` reports on it.

### `name-4_port_pins`

<div class="berc-sheet" markdown>
![The test schematic name-4_port_pins](../../assets/schematics/name-4_port_pins.svg#only-light){ width="1897" }
![The test schematic name-4_port_pins](../../assets/schematics/name-4_port_pins-dark.svg#only-dark){ width="1897" }
</div>

```text
  suggestion NAME-4 #gz0    /LOG_RX joins U1.32 (PA10) and names one end only: whose RX is it?
                            net /LOG_RX, pin U1.32
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
  suggestion NAME-4 #2pw    /LOG_TX joins U1.29 (PA9) and names one end only: whose TX is it?
                            net /LOG_TX, pin U1.29
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
```

### `name-4_uart_names`

<div class="berc-sheet" markdown>
![The test schematic name-4_uart_names](../../assets/schematics/name-4_uart_names.svg#only-light){ width="1218" }
![The test schematic name-4_uart_names](../../assets/schematics/name-4_uart_names-dark.svg#only-dark){ width="1218" }
</div>

```text
  suggestion NAME-4 #kr1    /DBG_TX_MCU_RX is named by a driver and a receiver but joins U1.6 (UART3_RX), U4.2 (RXD): two RXs on one line
                            net /DBG_TX_MCU_RX, pin U1.6, pin U4.2
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
  suggestion NAME-4 #ee7    /GPS_RX joins U1.2 (UART1_RX), U2.1 (TXD) and names one end only: whose RX is it?
                            net /GPS_RX, pin U1.2, pin U2.1
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
  suggestion NAME-4 #me5    /GPS_TX joins U1.1 (UART1_TX), U2.2 (RXD) and names one end only: whose TX is it?
                            net /GPS_TX, pin U1.1, pin U2.2
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
  suggestion NAME-4 #7t2    /MCU_TX_DBG_RX is named by a driver and a receiver but joins U1.5 (UART3_TX), U4.1 (TXD): two TXs on one line
                            net /MCU_TX_DBG_RX, pin U1.5, pin U4.1
                            fix: name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong
```

NAME-4 also fires on the test schematics of other checks: `bom-4_resistor_arrays`, `bom-4_two_groups`, `boot-6_blocked_bootloader`, `boot-9_loaded_straps`, `conn-3_one_way_on_bus`, `dbg-11_uart_spi_resistors`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-25_two_hosts`, `err-1_mcu_errata`, `err-1_mii_series_resistors`, `eth-11_rmii_outputs`, `eth-11_series_resistors`, `hs-1_values_by_bus`, `lib-2_standard_pinouts`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-5_one_way_signals`, `lvl-6_shared_free_pins`, `lvl-7_supplies_without_signals`, `mux-1_swapped_signals`, `mux-7_signal_on_two_pins`, `rate-20_termination_fault`, `ser-13_can_termination_place`, `ser-21_modem_lines`, `ser-21_transistor_circuits`, `ser-25_termination_without_power`, `test-5_bring_up_test_points`, `wire-1_single_pin_nets`.

<!-- berc:generated-end -->
