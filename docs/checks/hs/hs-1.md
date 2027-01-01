# `HS-1` PCIe, USB 3 or DP lane with wrong AC coupling capacitors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-10 |

**Missing:** capacitors inside modules, missing capacitors on SATA, lanes through a multiplexer.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The direction in the names of the PCIe, USB 3, SATA and DisplayPort lane pins, the DisplayPort AUX pins, and the capacitors in series between them and the other end of the line: another IC, a USB connector, or a connector with PCIe, SATA or DisplayPort contact names. The part data gives the highest PCIe rate of a part ([`pcie_lanes`](../../part-database.md#pcie-lanes)).

**What it catches.** A PCIe, USB 3 or DisplayPort main-link pair with the series AC coupling capacitors missing, on the wrong side, or present twice: no capacitor in the lines that an IC sends, capacitors in the PCIe lines that it receives from a connector, several capacitors in series, or one of a wrong value. DisplayPort AUX without capacitors, and SATA with capacitors that are too large.

**Why it matters.** These links are AC coupled by specification: transmitter and receiver each set their own common-mode voltage, and only the series cap lets them disagree. Without it the two common modes fight through the termination, the receiver sits outside its input range and the link does not train, or trains at a lower rate. Two caps in series halve the capacitance and add a second discontinuity. The rule of thumb is one cap per lane, at the transmitter side: a host board caps its own TX lanes, an add-in card caps its own TX lanes, and the board that has both ends caps both directions. DisplayPort wants caps on all main-link lanes and on AUX; HDMI and USB 2.0 want none (SLLA414 §2.1, §2.3).

**Example.** A Raspberry Pi CM4 carrier with an on-board VL805 USB 3 host controller instead of an M.2 socket. The CM4 has caps on its own PCIe TX and REFCLK, but its RX pair needs caps close to the driving source, the VL805's TX (CM4 §2.3). A carrier copied from the M.2 version, where the SSD brings its own TX caps, has none on that pair, and the VL805 never appears on the bus.

**How to check.** better_erc (`erc_checks/src/hs/hs_1.rs`) follows each lane pin of an IC (`PETP0`, `PCIE_TX_P`, `SSTXP`, `DP_ML0_P`) through capacitors, resistors, chokes and switches, at most `max_hops` parts, and counts the capacitors:

| Line | Capacitors | Source |
|---|---|---|
| PCIe or USB 3, an IC's TX to another IC's RX | one | PCIe Base Specification §4.3.5.1: each lane is AC coupled, and on a single board the capacitors may be anywhere along it |
| PCIe, an IC's TX to a connector | one | PCIe Base Specification §4.3.5.1: at a connector they are on the transmitter's side |
| PCIe, an IC's RX to a connector | none, the other board has them | The same, and PICMG COM Express Carrier Board Design Guide §2.3.4 |
| USB 3, an IC's TX to a USB connector | one | SLLA414 §2.1 |
| DisplayPort main link, an IC's output to a DisplayPort connector | one | PICMG COM Express Carrier Board Design Guide, DisplayPort section p. 56 |
| DisplayPort AUX, an IC to a DisplayPort connector | one | SN75DP130 datasheet, electrical characteristics p. 7 |

At least two lines of a link must have the same fault. Missing capacitors are reported for ICs only: a module, or a part of unknown kind, may have them inside. A way around the capacitors, as the switch for a passive HDMI adaptor on AUX, does not count.

The nominal value of a single capacitor must be in the range of the bus. One that does not read is left out.

| Line | Range | Settings | Source |
|---|---|---|---|
| PCIe | 75 to 265 nF | `pcie_min`, `pcie_max` | PCIe Base Specification 3.0, Table 4-18, for 2.5 and 5 GT/s |
| PCIe, a transmitter that supports 8 GT/s by its part data | 176 to 265 nF | `pcie_gen3_min`, `pcie_max` | The same for 8 GT/s. PI7C9X3G606GP datasheet p. 288, note 14: every platform with such a transmitter needs it, also at a lower rate |
| USB 3, DisplayPort main link | 75 to 265 nF | `lane_min`, `lane_max` | TUSB1046A-DCI datasheet §6.7 |
| DisplayPort AUX | 75 to 200 nF | `lane_min`, `aux_max` | SN75DP130 datasheet p. 7 |
| SATA, both directions | at most 12 nF | `sata_max` | SN75LVCP601 datasheet §6.3 |

The ranges of USB 3 and DisplayPort are the widest that the sources give: SPRACP4 Table 3-5 asks for 175 to 265 nF on DisplayPort, older receivers take 75 to 200 nF.

Not judged: missing capacitors on SATA, capacitors in the USB 3 RX lines of a connector, and links through multiplexers, redrivers and retimers.

**Fix.** Put one capacitor in each line on the transmitter side, both of a pair the same package and side by side (SPRAAR7 §3.10), and remove those that the other board already has. PCIe takes 75-265 nF at 2.5 and 5 GT/s and 176-265 nF at 8 GT/s (PCIe Base Specification 3.0, Table 4-18): 220 nF fits every rate. USB 3, DisplayPort and AUX work with 100 nF, SATA with 10 nF.

**References.** PCI-SIG *PCI Express Base Specification*, revision 3.0 (2010), §4.3.5.1 and Table 4-18; PICMG *COM Express Carrier Board Design Guide*, revision 2.0 (2013), §2.3.4, §2.3.5 and p. 56; SLLA414 §2.1-2.4; Diodes *PI7C9X3G606GP datasheet*, DS43484 Rev 5-2 (2026), p. 287-288; TI *TUSB1046A-DCI datasheet*, SLLSF13B, §6.7; TI *SN75DP130 datasheet*, SLLSE57E, p. 7; TI *SN75LVCP601 datasheet*, SLLSE41H, §6.3; SPRACP4 §3.1.1.1, §3.2.1.1 (Table 3-5), §3.3.1.4; CM4 §2.3; SPRAAR7 §3.10.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-1"]`, or for one run with `--set HS-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-1.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |
| `HS-1.pcie_min` | 0.000000075 F | the smallest coupling capacitor of a PCIe lane |
| `HS-1.pcie_gen3_min` | 0.000000176 F | the smallest coupling capacitor of a PCIe lane whose transmitter supports 8 GT/s by its part data |
| `HS-1.pcie_max` | 0.000000265 F | the largest coupling capacitor of a PCIe lane |
| `HS-1.lane_min` | 0.000000075 F | the smallest coupling capacitor of a USB 3 or DisplayPort lane and of DisplayPort AUX |
| `HS-1.lane_max` | 0.000000265 F | the largest coupling capacitor of a USB 3 or DisplayPort main lane |
| `HS-1.aux_max` | 0.0000002 F | the largest coupling capacitor of DisplayPort AUX |
| `HS-1.sata_max` | 0.000000012 F | the largest coupling capacitor of a SATA lane |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-1` reports on it.

### `hs-1_capacitor_values`

<div class="berc-sheet" markdown>
![The test schematic hs-1_capacitor_values](../../assets/schematics/hs-1_capacitor_values.svg#only-light){ width="2070" }
![The test schematic hs-1_capacitor_values](../../assets/schematics/hs-1_capacitor_values-dark.svg#only-dark){ width="2070" }
</div>

```text
  error      HS-1 #5m1      PCIe lines between U1 and U2 have AC coupling capacitors of 10 nF (C1 and C2), the bus takes 75 nF to 265 nF: U1.1 PETP0 to U2.3 PERP0 and U1.2 PETN0 to U2.4 PERN0
                            net /A_TX_N, net /A_TX_P, part U1, part U2
                            related: part C1, part C2, pin U1.1, pin U1.2, pin U2.3, pin U2.4
                            pcie_min = 75 nF (derived HS-1 default)
                            pcie_max = 265 nF (derived HS-1 default)
                            fix: 220 nF in each line, which every PCIe rate takes
```

### `hs-1_coupling_capacitors`

<div class="berc-sheet" markdown>
![The test schematic hs-1_coupling_capacitors](../../assets/schematics/hs-1_coupling_capacitors.svg#only-light){ width="1633" }
![The test schematic hs-1_coupling_capacitors](../../assets/schematics/hs-1_coupling_capacitors-dark.svg#only-dark){ width="1633" }
</div>

```text
  error      HS-1 #aj4      PCIe lines that U2 sends to U1 have no AC coupling capacitors: U2.1 PETP0 to U1.3 PERP0 and U2.2 PETN0 to U1.4 PERN0
                            net /A_BACK_N, net /A_BACK_P, part U1, part U2
                            related: pin U1.3, pin U1.4, pin U2.1, pin U2.2
                            fix: one capacitor in each line that U2 sends, both of a pair side by side
  error      HS-1 #k5b      PCIe lines that U3 receives from J1 have AC coupling capacitors (C3 and C4): U3.3 PERP0 to J1.3 PERp0 and U3.4 PERN0 to J1.4 PERn0; the transmitter behind the connector has its own
                            net /B_RX_N, net /B_RX_P, part J1, part U3
                            related: part C3, part C4, pin J1.3, pin J1.4, pin U3.3, pin U3.4
                            fix: connect the receive lines of U3 to J1 without capacitors
  error      HS-1 #d6n      PCIe lines that U3 sends to J1 have no AC coupling capacitors: U3.1 PETP0 to J1.1 PETp0 and U3.2 PETN0 to J1.2 PETn0
                            net /B_TX_N, net /B_TX_P, part J1, part U3
                            related: pin J1.1, pin J1.2, pin U3.1, pin U3.2
                            fix: one capacitor in each line that U3 sends, both of a pair side by side
  error      HS-1 #gkn      PCIe lines that U5 sends to U6 have several AC coupling capacitors in series (C7, C8, C9 and C10): U5.1 PETP0 to U6.3 PERP0 and U5.2 PETN0 to U6.4 PERN0
                            net /D_TX_N, net /D_TX_P, part U5, part U6
                            related: part C7, part C8, part C9, part C10, pin U5.1, pin U5.2, pin U6.3, pin U6.4
                            fix: keep one capacitor in each line
  error      HS-1 #5gv      USB 3 lines that U7 sends to J3 have no AC coupling capacitors: U7.1 SSTXP to J3.A2 TX1+ and U7.2 SSTXN to J3.A3 TX1-
                            net /E_TX_N, net /E_TX_P, part J3, part U7
                            related: pin J3.A2, pin J3.A3, pin U7.1, pin U7.2
                            fix: one capacitor in each line that U7 sends, both of a pair side by side
  error      HS-1 #qfn      DisplayPort lines that U9 sends to J5 have no AC coupling capacitors: U9.1 DP_ML0_P to J5.1 ML_LANE0+ and U9.2 DP_ML0_N to J5.3 ML_LANE0-
                            net /G_ML_N, net /G_ML_P, part J5, part U9
                            related: pin J5.1, pin J5.3, pin U9.1, pin U9.2
                            fix: one capacitor in each line that U9 sends, both of a pair side by side
```

### `hs-1_values_by_bus`

```text
  error      HS-1 #g7w      PCIe lines between U1 and J1 have AC coupling capacitors of 100 nF (C1 and C2), a transmitter for 8 GT/s takes 176 nF to 265 nF: U1.AT8 SERDES0_TX0_P/PCIE1_TXP0 to J1.1 PETp0 and U1.AU8 SERDES0_TX0_N/PCIE1_TXN0 to J1.2 PETn0
                            net /A_TX_N, net /A_TX_P, part J1, part U1
                            related: part C1, part C2, pin J1.1, pin J1.2, pin U1.AT8, pin U1.AU8
                            pcie_gen3_min = 176 nF (derived HS-1 default)
                            pcie_max = 265 nF (derived HS-1 default)
                            PCIe rate = 8 GT/s or more (partdb builtin:ti/am69.toml AM69, AM69A)
                            fix: 220 nF in each line, which every PCIe rate takes
  error      HS-1 #35c      USB 3 lines between U3 and J3 have AC coupling capacitors of 10 nF (C5 and C6), the bus takes 75 nF to 265 nF: U3.1 SSTXP to J3.6 SSTX+ and U3.2 SSTXN to J3.5 SSTX-
                            net /C_TX_N, net /C_TX_P, part J3, part U3
                            related: part C5, part C6, pin J3.5, pin J3.6, pin U3.1, pin U3.2
                            lane_min = 75 nF (derived HS-1 default)
                            lane_max = 265 nF (derived HS-1 default)
                            fix: 100 nF in each line
  error      HS-1 #7rw      DisplayPort AUX lines that U5 sends to J5 have no AC coupling capacitors: U5.3 DP_AUX_P to J5.15 AUX_CH+ and U5.4 DP_AUX_N to J5.17 AUX_CH-
                            net /E_AUX_N, net /E_AUX_P, part J5, part U5
                            related: pin J5.15, pin J5.17, pin U5.3, pin U5.4
                            fix: one capacitor in each line that U5 sends, both of a pair side by side
  error      HS-1 #1yh      DisplayPort lines between U5 and J5 have AC coupling capacitors of 1 µF (C9 and C10), the bus takes 75 nF to 265 nF: U5.1 DP_ML0_P to J5.1 ML_LANE0+ and U5.2 DP_ML0_N to J5.3 ML_LANE0-
                            net /E_ML_N, net /E_ML_P, part J5, part U5
                            related: part C9, part C10, pin J5.1, pin J5.3, pin U5.1, pin U5.2
                            lane_min = 75 nF (derived HS-1 default)
                            lane_max = 265 nF (derived HS-1 default)
                            fix: 100 nF in each line
  error      HS-1 #dw9      SATA lines between U7 and J7 have AC coupling capacitors of 100 nF (C15, C16, C17 and C18), the bus takes at most 12 nF: U7.1 SATA_TXP to J7.2 SATA_TX+, U7.2 SATA_TXN to J7.3 SATA_TX-, U7.3 SATA_RXP to J7.6 SATA_RX+ and U7.4 SATA_RXN to J7.5 SATA_RX-
                            net /G_RX_N, net /G_RX_P, net /G_TX_N, net /G_TX_P, part J7, part U7
                            related: part C15, part C16, part C17, part C18, pin J7.2, pin J7.3, pin J7.5, pin J7.6, pin U7.1, pin U7.2, pin U7.3, pin U7.4
                            sata_max = 12 nF (derived HS-1 default)
                            fix: 10 nF in each line
```

HS-1 also fires on the test schematics of other checks: `hs-10_pair_polarity`, `hs-12_lane_directions`.

<!-- berc:generated-end -->
