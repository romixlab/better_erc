# `HS-1` AC coupling caps on PCIe and DP lanes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Lane pin roles (TX/RX, which interface), series capacitors, connector vs on-board IC.

**What it catches.** A PCIe, USB 3 or DisplayPort main-link pair with the series AC coupling capacitors missing, in the wrong place, or present twice: no cap on a transmitter's lane, caps added on a lane that the board across the connector already caps, or caps on both ends of an on-board link.

**Why it matters.** These links are AC coupled by specification: transmitter and receiver each set their own common-mode voltage, and only the series cap lets them disagree. Without it the two common modes fight through the termination, the receiver sits outside its input range and the link does not train, or trains at a lower rate. Two caps in series halve the capacitance and add a second discontinuity. The rule of thumb is one cap per lane, at the transmitter side: a host board caps its own TX lanes, an add-in card caps its own TX lanes, and the board that has both ends caps both directions. DisplayPort wants caps on all main-link lanes and on AUX; HDMI and USB 2.0 want none (SLLA414 §2.1, §2.3).

**Example.** A Raspberry Pi CM4 carrier with an on-board VL805 USB 3 host controller instead of an M.2 socket. The CM4 has caps on its own PCIe TX and REFCLK, but its RX pair needs caps close to the driving source, the VL805's TX (CM4 §2.3). A carrier copied from the M.2 version, where the SSD brings its own TX caps, has none on that pair, and the VL805 never appears on the bus.

**How to check.** Find the high-speed pairs by pin role of the IC (PCIe PETp/PERp, USB SSTX/SSRX, DP ML_Lane) and follow each to its far end through series parts (`NET-10`). On an IC-to-IC link each TX pair needs exactly one series cap; on an IC-to-connector link only the board's own TX pairs get one; RX pairs from a connector get none. Part data must say when an IC has the caps inside (the CM4 module does on its TX lanes).

**Fix.** Add 0402 caps on the transmitter side of each missing lane (SPRACP4 Table 3-5 gives 175-265 nF for DP main lanes; DP AUX takes 75-200 nF per the DP 1.2 note in AN346 §1.3); remove the duplicate where both ends cap one lane. Same package for both caps of a pair, placed side by side (SPRAAR7 §3.10).

**References.** SLLA414 §2.1-2.4; SPRACP4 §3.1.1.1, §3.2.1.1 (Table 3-5), §3.3.1.4; CM4 §2.3; SPRAAR7 §3.10; Pericom/Diodes *AN346 PI3EQXDP1201 DP Application Information* (2012) §1.3, [diodes.com AN346](https://www.diodes.com/assets/App-Note-Files/AN346-P.pdf).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
