# `LAY-30` Protection part far from its connector or after the branch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The protection parts on lines that leave the board, and the order of the parts along the track from the connector.

**What it catches.** A TVS or an ESD array that is far from the connector pin, sits on a branch, comes after the protected part on the track, or reaches ground through a long track.

**Why it matters.** An ESD strike rises in less than a nanosecond. Each millimetre of track to the protection part or from it to ground adds about 1 nH and lifts the voltage that the protected pin sees. A protection part behind the chip protects nothing.

**Example.** A USB ESD array sits beside the MCU, 40 mm from the socket. The schematic is right, and the strike meets the MCU first.

**How to check.** Walk the net from the connector pin. The protection part has to be the first part met and its pad has to be on the way, not at the end of a branch. Its ground pad needs a via or a pour at the pad.

**Fix.** Move the part to the connector, route the line through its pad, and put ground vias at its ground pad.

**References.** TI SLVA680, *ESD Protection Layout Guide* ([ti.com](https://www.ti.com/lit/an/slva680a/slva680a.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
