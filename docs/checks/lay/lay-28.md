# `LAY-28` Differential pair skewed, uncoupled or uneven

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The differential pairs of the board (`NET-37`), each with its nets on both sides of the parts in series with it, and the way of both lines from the part that drives them to each other one.

**What it catches.** A length difference above the limit of the interface, a different number of vias, long stretches where the two lines run apart, and a series part or a test point placed unevenly. All that is wrong with the pairs of one port is one finding, with the worst pair first.

**Why it matters.** The two halves cancel each other's field only while they run side by side and arrive together. A length difference turns part of the signal into common mode, which radiates and closes the eye.

**Example.** An HDMI pair has 4 mm of skew after its ESD array: one line goes around a capacitor.

**How to check.** Measure both lines from end to end: along the tracks, through the vias by the thickness of the stackup, and inside the packages where a footprint states a length from the pad to the die. Where the stackup states the permittivity, compare the delay of each layer and not the length, and allow for an error of 10 % between two different layers. Without a stackup, two lines with different vias have no known difference.

- **Length.** There are two limits. Past the limit of the standard the finding is a warning. Past the length of the layout guide, but within the standard, it is a suggestion. The table lists both.
- **Vias.** Both lines need the same number. Another number is a suggestion on the interfaces of the two TI guides, and a candidate elsewhere.
- **Stretches apart.** The two lines count as apart where they are more than `spread` times their usual distance from each other, or on different layers. The first `breakout` beside each part is left out. More than `apart` in all is a candidate.
- **Parts.** A series part or a test point that sits more than `uneven` farther along one line than on the other is a candidate. Two that stand side by side on the board are right, also where one line is longer before them.

| Link | Layout guide | Limit | Where the limit is from |
|---|---|---|---|
| USB 2.0 at 480 Mbit/s | 1.27 mm | 100 ps | what the standard allows the cable alone |
| HDMI | 0.127 mm | 0.15 bit times: 25 ps at 6 Gbit/s | the standard, for a source |
| DisplayPort | 0.127 mm | 20 ps | the standard |
| SATA | 0.127 mm | 20 ps | the standard, for a transmitter |
| SGMII | 0.127 mm | 20 ps | the data sheet of a PHY |
| USB 3, PCIe | 0.127 mm | none at hand | |
| DDR clock and strobes | 0.508 mm | none at hand | |

Where the project file states the `speed` of the HDMI data pairs, the limit follows that. Where it does not, HDMI counts as 6 Gbit/s, the top rate of HDMI 2.0, and a pair past that limit is only a suggestion. A pair that goes into an IC has the limit of an HDMI input, 112 ps at any rate; each pair of a port counts by its own direction. Without a stackup the delay is not known, and the check takes the least it can be, at the speed of light. A limit that the project file sets for a link takes the place of both: more than that is a warning, less is no finding.

USB 2.0 has its limits at 480 Mbit/s only. A pair with a slower `speed` in the project file, or with a slower part at one end, is not judged. Where neither tells the speed, `USB_FS`, `USBFS` or `OTG_FS` in the name of a net or a pin of the pair means full speed. `USB_HS`, `USBHS` and `OTG_HS` do not tell it, as the OTG_HS pins of an STM32F405 run at full speed (DS8626, 3.31): with such a name the speed is not known. Where the speed is not known, the pair is a candidate. Ethernet MDI, MIPI, clock, and other pairs have no limit in the documents below: a difference above `other` is a candidate, and a warning once the project file sets `other`. A pair that leads over a copper pour is left out with a note. The values of `other`, `spread`, `apart`, and `uneven` are chosen; `breakout` is the 0.25 inch of SPRAAR7J, 3.3.

**Fix.** Add length to the shorter line close to where the difference arises, keep the lines together around parts, and give both the same vias. Where the two pads have different lengths inside the package, state them in the footprint (*Pad to die length* in KiCad).

**References.** Layout guides: TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, 3.3, 3.9, 3.10, and Appendix A ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SLLA414A, *High-Speed Layout Guidelines for Signal Conditioners and USB Hubs*, 2.4 and 4.9 ([ti.com](https://www.ti.com/lit/an/slla414a/slla414a.pdf)); Microchip, *SDRAM hardware aspects*, for DDR. Limits: *USB 2.0 specification*, 7.1.3 and table 7-12; *Serial ATA Revision 3.0*, table 31, TX differential skew ([sata-io.org](https://sata-io.org/system/files/specifications/SerialATA_Revision_3_0_Gold.pdf)); for HDMI, TI *TMDS181*, switching characteristics, tSK_INTRA and tRX_INTRA ([ti.com](https://www.ti.com/lit/ds/symlink/tmds181.pdf)); for DisplayPort, TI *DisplayPort Design Guide*, April 2009; for SGMII, TI SNLS663A, *DP83TC814R-Q1*, layout guidelines.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
