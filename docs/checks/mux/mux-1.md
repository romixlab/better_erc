# `MUX-1` Bus signal on a pin named for another signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1 |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Net names, pin names.

**What it catches.** A net whose name carries an interface signal (`SCL`, `SDA`, `MISO`, `MOSI`, `TX`, `RX`, `D+`) landing on a pin whose name carries a different one: SDA on an SCL pin, MISO on MOSI, TX on TX.

**Why it matters.** Swapped I2C lines, SPI data lines or UART TX/RX are the most common board bring-up bug and the cheapest to catch: the schematic tells you twice what each wire is. The catch is UART and SPI naming: `TX → RX` across parts is correct, and SPI pin names on a peripheral may be from its own point of view (`SDI`, `SDO`, `DIN`).

**Example.** A sensor's `SDA` pin on the net `I2C1_SCL` because the symbol pins were drawn in the other order than the MCU's: the bus never acknowledges, and the scope shows clock on the data line.

**How to check.** Normalise signal names on nets and pins (`IMP-1`); I2C and clock signals must match, UART TX must meet RX, SPI MOSI/SDO of the controller must meet MOSI/SDI of the peripheral, and a pin with an alternate-function list (`NET-12`) is matched against all of its names. better_erc (`erc_checks/src/mux/mux_1.rs`, the signal grammar in `erc_analysis::names`) reads the I2C, SPI, USB and CAN signal a named net carries (`I2C1_SCL`, `SPI_MOSI`, `USB_D+`, `CAN_H`) and every pin on it by all its names: the pin name split at `/` (`PB6/I2C1_SCL`), the alternate chosen and the symbol's alternates. A pin whose names carry signals of the net's interface, none of them the net's, is a finding; `SDI`, `SDO`, `DIN` and `DOUT` fit either SPI data net, since they are named from the part's side. UART is judged pin against pin, because a net named `TX` may be named from either end: outputs of two parts on one net, or inputs of two parts with no output and no connector to bring one, are findings; connector and test point pins are left out. A CAN or LIN transceiver and an Ethernet PHY name their pins from the controller's side, so TXD is an input there; the pin type tells the same on other parts without firmware. An MCU's pin at such a part is judged by the function that the part needs: CAN names (`FDCAN1_RX`) at a CAN transceiver, Ethernet names (`ETH_TXD0`, `RMII_RXD1`) at a PHY. Its UART alternates do not count there, and a pin with no such function gives no verdict. An analog switch crossed on both of its sides only passes a crossed USB pair on and is not reported. Where part data says that a setting exchanges D+ and D- (the USB251xB hubs), all crossed pairs of the part are one warning: until the setting is made, the link does not work. The setting exchanges the two lines of one port, so a port with only one of its lines wrong stays an error. Alternate functions from part data (`NET-12`) will add the MCU pins whose symbols list none.

**Fix.** Swap the connection, or rename the net if the name is the error.

**References.** The interface specs per bus; [I2C](../i2c/index.md) for bus checks that build on this one.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-1` reports on it.

### `mux-1_controller_functions`

<div class="berc-sheet" markdown>
![The test schematic mux-1_controller_functions](../../assets/schematics/mux-1_controller_functions.svg#only-light){ width="1354" }
![The test schematic mux-1_controller_functions](../../assets/schematics/mux-1_controller_functions-dark.svg#only-dark){ width="1354" }
</div>

```text
  error      MUX-1 #zh4     net /ETH_TXD1: inputs meet with no output: nothing drives the line (U1.6 PC5, U3.2 TXD1)
                            net /ETH_TXD1, part U1, part U3
                            related: pin U1.6, pin U3.2
                            fix: join an output to an input: TX to RX between UARTs, TXD to TXD at a CAN transceiver or Ethernet PHY
```

### `mux-1_swapped_signals`

<div class="berc-sheet" markdown>
![The test schematic mux-1_swapped_signals](../../assets/schematics/mux-1_swapped_signals.svg#only-light){ width="1496" }
![The test schematic mux-1_swapped_signals](../../assets/schematics/mux-1_swapped_signals-dark.svg#only-dark){ width="1496" }
</div>

```text
  error      MUX-1 #eb0     net /I2C1_SCL (SCL) lands on U2.4 SDA (SDA)
                            net /I2C1_SCL, part U2
                            related: pin U2.4
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #027     net /I2C1_SDA (SDA) lands on U2.3 SCL (SCL)
                            net /I2C1_SDA, part U2
                            related: pin U2.3
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #pk5     net /SPI_MISO (MISO) lands on U3.4 MOSI (MOSI)
                            net /SPI_MISO, part U3
                            related: pin U3.4
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #hwx     net /SPI_MOSI (MOSI) lands on U3.5 MISO (MISO)
                            net /SPI_MOSI, part U3
                            related: pin U3.5
                            fix: swap the connection, or rename the net if the name is the error
```

### `mux-1_transceivers_and_hubs`

<div class="berc-sheet" markdown>
![The test schematic mux-1_transceivers_and_hubs](../../assets/schematics/mux-1_transceivers_and_hubs.svg#only-light){ width="1724" }
![The test schematic mux-1_transceivers_and_hubs](../../assets/schematics/mux-1_transceivers_and_hubs-dark.svg#only-dark){ width="1724" }
</div>

```text
  error      MUX-1 #kd5     net /CAN_B_RX: outputs of two parts meet: both drive the line (U4.4 PD1, U5.4 RXD)
                            net /CAN_B_RX, part U4, part U5
                            related: pin U4.4, pin U5.4
                            fix: join an output to an input: TX to RX between UARTs, TXD to TXD at a CAN transceiver or Ethernet PHY
  error      MUX-1 #mw9     net /CAN_B_TX: inputs meet with no output: nothing drives the line (U4.3 PD0, U5.1 TXD)
                            net /CAN_B_TX, part U4, part U5
                            related: pin U4.3, pin U5.1
                            fix: join an output to an input: TX to RX between UARTs, TXD to TXD at a CAN transceiver or Ethernet PHY
  error      MUX-1 #37d     net /USB_B_DM (D-) lands on U8.4 D+ (D+)
                            net /USB_B_DM, part U8
                            related: pin U8.4
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #f85     net /USB_B_DP (D+) lands on U8.3 D- (D-)
                            net /USB_B_DP, part U8
                            related: pin U8.3
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #8hx     net /USB_E_DM (D-) lands on U10.5 USBDP_DN3 (D+)
                            net /USB_E_DM, part U10
                            related: pin U10.5
                            fix: swap the connection, or rename the net if the name is the error
  error      MUX-1 #k5p     net /USB_F_DP (D+) lands on U10.1 USBDM_DN2 (D-)
                            net /USB_F_DP, part U10
                            related: pin U10.1
                            fix: swap the connection, or rename the net if the name is the error
  warning    MUX-1 #yqk     U6 has D+ and D- crossed (U6.2 USBDP_DN2 on /USB_A_DM, U6.1 USBDM_DN2 on /USB_A_DP): a setting of the part exchanges them, and until it is made the link does not work
                            net /USB_A_DM, net /USB_A_DP, part U6
                            related: pin U6.1, pin U6.2
                            fix: swap the pair, or make the setting and note it on the sheet
```

MUX-1 also fires on the test schematics of other checks: `name-4_uart_names`, `ser-7_can_lines_crossed`, `short-12_pair_halves_tied`.

<!-- berc:generated-end -->
