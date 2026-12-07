# `USB-15` SuperSpeed pairs without an orientation mux

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** SuperSpeed pins of the receptacle, what they reach.

**What it catches.** A USB 3 single-lane PHY wired to only one set of TX/RX pairs of a Type-C receptacle (TX1/RX1 or TX2/RX2), with no mux and no PHY that handles both orientations.

**Why it matters.** Which TX/RX pair set is live depends on the plug orientation and the cable twist; the spec requires "the functional equivalent of a switch" in both host and device to route the PHY to the connected pairs, steered by which CC pin is terminated. Without one, the link is SuperSpeed in one orientation and falls back to USB 2.0 (or fails) in the other.

**Example.** A USB 3 camera board routes its controller's single SuperSpeed lane to A2/A3 (TX1) and B11/B10 (RX1) only. Flipped, the camera enumerates as a High-Speed device at a tenth of the bandwidth. A HD3SS3212 between the PHY and both pair sets, its select pin driven by the CC controller's orientation output, fixes it.

**How to check.** On each Type-C receptacle, if the TX1/RX1 and TX2/RX2 pins are used, both sets must reach either a mux (by part class) or a PHY whose part data says it handles both lanes.

**Fix.** A 2:1 SuperSpeed mux (HD3SS3212 class) steered by orientation, a controller with an integrated mux, or a dual-lane PHY.

**References.** Type-C §4.5.1.1 (data bus interface and plug flip-ability, Figure 4-3), Table 3-4 (pin assignments); TI, *HD3SS3212x Two-Channel Differential 2:1/1:2 USB3.1 Mux/Demux*, SLASE74F (2016), §10 (application), [ti.com/lit/ds/symlink/hd3ss3212.pdf](https://www.ti.com/lit/ds/symlink/hd3ss3212.pdf).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
