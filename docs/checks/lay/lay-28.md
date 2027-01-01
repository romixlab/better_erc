# `LAY-28` Differential pair skewed, uncoupled or uneven

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The differential pairs of the board (`NET-37`), each with its nets on both sides of the parts in series with it, and the way of both lines from the part that drives them to each other one.

**What it catches.** A length difference above the limit of the interface, a different number of vias, long stretches where the two lines run apart, and a series part or a test point placed unevenly. All that is wrong with a pair is one finding.

**Why it matters.** The two halves cancel each other's field only while they run side by side and arrive together. A length difference turns part of the signal into common mode, which radiates and closes the eye.

**Example.** An HDMI pair has 4 mm of skew after its ESD array: one line goes around a capacitor.

**How to check.** Measure both lines from end to end: along the tracks, through the vias by the thickness of the stackup, and inside the packages where a footprint states a length from the pad to the die. Where the stackup states the permittivity, compare the delay of each layer and not the length, and allow for an error of 10 % between two different layers. Without a stackup, two lines with different vias have no known difference.

- **Length.** The two lines may differ by the limit of the interface: 1.27 mm for USB 2.0, 0.127 mm for USB 3, PCIe, SATA, HDMI, DisplayPort, and SGMII, 0.508 mm for the clock and the strobes of DDR. More than that is a warning.
- **Vias.** Both lines need the same number. Another number is a warning on the interfaces of the two TI guides, and a candidate elsewhere.
- **Stretches apart.** The two lines count as apart where they are more than `spread` times their usual distance from each other, or on different layers. The first `breakout` beside each part is left out. More than `apart` in all is a candidate.
- **Parts.** A series part or a test point that sits more than `uneven` farther along one line than on the other is a candidate.

USB 2.0 has these limits at 480 Mbit/s only. A pair with a slower `speed` in the project file, or with a slower part at one end, is not judged. Where the speed is not known, the pair is a candidate. Ethernet MDI, MIPI, clock, and other pairs have no limit in the documents below: a difference above `other` is a candidate, and a warning once the project file sets `other`. A pair that leads over a copper pour is left out with a note. The values of `other`, `spread`, `apart`, and `uneven` are chosen; `breakout` is the 0.25 inch of SPRAAR7J, 3.3.

**Fix.** Add length to the shorter line close to where the difference arises, keep the lines together around parts, and give both the same vias. Where the two pads have different lengths inside the package, state them in the footprint (*Pad to die length* in KiCad).

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, 3.3, 3.9, 3.10, and Appendix A ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SLLA414A, *High-Speed Layout Guidelines for Signal Conditioners and USB Hubs*, 2.4 and 4.9 ([ti.com](https://www.ti.com/lit/an/slla414a/slla414a.pdf)); Microchip, *SDRAM hardware aspects*, for DDR.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
