# `LAY-30` Protection part far from its connector or after the branch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The connectors that a cable or a plug goes into, and the first protection part on each of their lines: a TVS or zener diode or an ESD array with a path to ground, a varistor, a gas tube or a spark gap. A line goes on behind a fuse, a ferrite bead, an inductor, a link or a resistor below 1 kΩ, on the way with the least resistance from the contacts. A terminating resistor between two lines of the connector and a resistor that biases a line from a rail lead nowhere. The tracks between the contact, the protection part and the chips behind it.

**What it catches.** A protection part that the track reaches after the protected part, that hangs on a branch of the line, or that is nearer to the protected part than to the connector. A long track from the connector to the protection part, or from that part to ground, is listed as a candidate.

**Why it matters.** An ESD strike rises in less than a nanosecond. Each millimetre of track to the protection part or from it to ground adds about 1 nH and lifts the voltage that the protected pin sees. A protection part behind the chip protects nothing.

**Example.** A USB ESD array sits beside the MCU, 40 mm from the socket. The schematic is right, and the strike meets the MCU first.

**How to check.** Walk the net from the connector pin. The protection part has to be the first part met and its pad has to be on the way, not at the end of a branch. A branch counts from `branch` on, without the pad itself. TI asks that the protected part be much farther from the TVS than the TVS is from the connector: a warning only when the protected chip is nearer and the track from the connector is longer than `distance`. A track longer than `distance` alone is a candidate, and so is a ground pad with no via or pour within `ground` along its tracks. The sources give no lengths, they say "as near as the design rules allow": the 0.5 mm of `branch`, the 15 mm of `distance` and the 3 mm of `ground` are chosen values. Lines that run through a pour are left out, as the parts on it have no order. Ground is left out where its zones have no current fill.

**Fix.** Move the part to the connector, route the line through its pad, and put ground vias at its ground pad.

**References.** TI SLVA680A, *ESD Protection Layout Guide*, sections 2.1 to 2.4 ([ti.com](https://www.ti.com/lit/an/slva680a/slva680a.pdf)); ST AN5686, sections 2.2 and 4 ([st.com](https://www.st.com/resource/en/application_note/an5686-pcb-layout-tips-to-maximize-esd-protection-efficiency-stmicroelectronics.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
