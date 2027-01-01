# `LAY-43` Series or filter part at the wrong end of its line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, NET-37 |

**Data it needs:** graph, part classes, rails, values, layout, board pads, board nets, board copper.

<!-- berc:facts-end -->

**Looks at.** The series resistors of up to 120 Ω on the fast nets (`NET-37`) with the track on both sides of them, and the beads, coils and RC filters on the lines of connectors.

**What it catches.** A source series resistor beside the receiver, or an input filter in the middle of the board instead of at its connector or pin.

**Why it matters.** A series resistor matches the driver to the line. At the far end it does nothing for the reflection that it is there to stop. A filter far from its connector lets the noise couple in behind it.

**Example.** The 33 Ω resistors of RMII TXD sit at the PHY although the MAC drives them.

**How to check.** A resistor is judged where exactly one pin is sure to drive the line and it is on one side of the resistor: the output of a clock part, an output of an Ethernet PHY by its part data, the push-pull output of a chip without firmware, or the end that the interface names (the MAC for TXD and TX_EN, the PHY for RXD and CRS_DV, the controller for the clock and MOSI of a memory). Lines that either end drives, and interfaces that go on to another board, are left out. It is a finding where the track from the driver to the resistor takes more than 1/6 of the rise time and is longer than the track from the resistor to the nearest receiver. The rise time is the `rise_time` of the net in the project file, else the one in the part data of the driver, else the setting `rise_time`; its 1 ns is a typical value of a CMOS clock output, and a resistor judged by it is only a candidate. The delay comes from the layers of the board, or is 5.8 ps/mm where the file has no stackup. Resistors at one driver are one finding. A filter is only a candidate: a bead or a coil that is nearer to the chip than to its connector and more than `filter_distance` of track from the connector, or an RC filter that is farther than that from both. Filters at an output, at a coaxial connector or a card socket are left out. The 10 mm of `filter_distance` is a chosen value.

**Fix.** Move the part to the driver, or the filter to the connector.

**References.** TI SNLA079D, *AN-1469 PHYTER Design & Layout Guide*, 5.1 and 6.1: series resistors as close as possible to the output ([ti.com](https://www.ti.com/lit/an/snla079d/snla079d.pdf)); Howard Johnson, *How Close is Close Enough?*: 1/6 of the rise time ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)); TI SWCA124, 1.09: the filter of a USB line close to its connector; SiTime SiT8008B data sheet, table 1: rise time.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-43"]`, or for one run with `--set LAY-43.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-43.rise_time` | 1 ns | how long an edge takes at a driver whose part data and net state nothing |
| `LAY-43.filter_distance` | 10 mm | the longest track between a filter and the end of the line it belongs to |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-43` reports on it.

### `lay-43_rmii_resistors`

<div class="berc-sheet" markdown>
![The test schematic lay-43_rmii_resistors](../../assets/schematics/lay-43_rmii_resistors.svg#only-light){ width="1411" }
![The test schematic lay-43_rmii_resistors](../../assets/schematics/lay-43_rmii_resistors-dark.svg#only-dark){ width="1411" }
</div>

```text
  warning    LAY-43 #vqk    R1 and R2 stand at the receiving end of their lines: 49.2 mm of track from U1.4, which drives /ETH_TXD1, and 3.2 mm from U2.23, R2 the farthest
                            part R1, part R2
                            related: net /ETH_TXD0, net /ETH_TXD0_R, net /ETH_TXD1, net /ETH_TXD1_R, pin U1.3, pin U1.4, pin U2.22, pin U2.23
                            driver = the controller drives TXD1 of ETH (derived the interfaces of the board (NET-28))
                            track = 49.2 mm (pcb lay-43_rmii_resistors.kicad_pcb)
                            rise time = 1 ns (derived LAY-43 default)
                            limit = 28.7 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: move the resistors beside U1
```

### `lay-43_series_parts`

<div class="berc-sheet" markdown>
![The test schematic lay-43_series_parts](../../assets/schematics/lay-43_series_parts.svg#only-light){ width="1886" }
![The test schematic lay-43_series_parts](../../assets/schematics/lay-43_series_parts-dark.svg#only-dark){ width="1886" }
</div>

```text
  warning    LAY-43 #75j    filters on the lines of J1 stand away from it, by the track: FB1 is 30 mm from J1.1 and 3 mm from U4.3
                            part FB1
                            related: net /IN_FAR, part J1, pin J1.1, pin U4.3
                            positions = along the tracks (pcb lay-43_series_parts.kicad_pcb)
                            filter_distance = 10 mm (derived LAY-43 default)
                            fix: move the filter to the connector, behind the protection against electrostatic discharge
  warning    LAY-43 #6vz    R1 stands at the receiving end of its line: 45 mm of track from X1.3, which drives /CLK_FAR, and 3 mm from U1.3
                            part R1
                            related: net /CLK_FAR, net /CLK_FAR_R, pin U1.3, pin X1.3
                            driver = an output of a clock part (derived the pin types)
                            track = 45 mm (pcb lay-43_series_parts.kicad_pcb)
                            rise time = 1 ns (derived LAY-43 default)
                            limit = 28.7 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: move the resistor beside X1.3
  warning    LAY-43 #xcx    filters on the lines of J3 stand away from it, by the track: R4 is 20 mm from J3.1 and 20 mm from U6.3
                            part R4
                            related: net /SENSE_MID, part J3, pin J3.1, pin U6.3
                            positions = along the tracks (pcb lay-43_series_parts.kicad_pcb)
                            filter_distance = 10 mm (derived LAY-43 default)
                            fix: move the filter to the connector or to the input it protects
```

<!-- berc:generated-end -->
