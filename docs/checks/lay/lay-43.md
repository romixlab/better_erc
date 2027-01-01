# `LAY-43` Series or filter part at the wrong end of its line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The series resistors of up to 120 Ω on the fast nets (`NET-37`) with the track on both sides of them, and the beads, coils and RC filters on the lines of connectors.

**What it catches.** A source series resistor beside the receiver, or an input filter in the middle of the board instead of at its connector or pin.

**Why it matters.** A series resistor matches the driver to the line. At the far end it does nothing for the reflection that it is there to stop. A filter far from its connector lets the noise couple in behind it.

**Example.** The 33 Ω resistors of RMII TXD sit at the PHY although the MAC drives them.

**How to check.** A resistor is judged where exactly one pin is sure to drive the line and it is on one side of the resistor: the output of a clock part, an output of an Ethernet PHY by its part data, the push-pull output of a chip without firmware, or the end that the interface names (the MAC for TXD and TX_EN, the PHY for RXD and CRS_DV, the controller for the clock and MOSI of a memory). Lines that either end drives, and interfaces that go on to another board, are left out. It is a finding where the track from the driver to the resistor takes more than 1/6 of the rise time and is longer than the track from the resistor to the nearest receiver. The rise time is the `rise_time` of the net in the project file, else the one in the part data of the driver, else the setting `rise_time`; its 1 ns is a typical value of a CMOS clock output, and a resistor judged by it is only a candidate. The delay comes from the layers of the board, or is 5.8 ps/mm where the file has no stackup. Resistors at one driver are one finding. A filter is only a candidate: a bead or a coil that is nearer to the chip than to its connector and more than `filter_distance` of track from the connector, or an RC filter that is farther than that from both. Filters at an output, at a coaxial connector or a card socket are left out. The 10 mm of `filter_distance` is a chosen value.

**Fix.** Move the part to the driver, or the filter to the connector.

**References.** TI SNLA079D, *AN-1469 PHYTER Design & Layout Guide*, 5.1 and 6.1: series resistors as close as possible to the output ([ti.com](https://www.ti.com/lit/an/snla079d/snla079d.pdf)); Howard Johnson, *How Close is Close Enough?*: 1/6 of the rise time ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)); TI SWCA124, 1.09: the filter of a USB line close to its connector; SiTime SiT8008B data sheet, table 1: rise time.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
