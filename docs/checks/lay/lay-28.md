# `LAY-28` Differential pair skewed, uncoupled or uneven

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, NET-37 |

**Data it needs:** graph, part classes, values, signal following, layout, board pads, board nets, board copper.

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

## Settings

Set them in the project file under `[checks."LAY-28"]`, or for one run with `--set LAY-28.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-28.usb2` | 1.27 mm | how much the two lines of a USB 2.0 high-speed pair may differ by the layout guide |
| `LAY-28.usb3` | 0.127 mm | how much the two lines of a USB 3 pair may differ by the layout guide |
| `LAY-28.pcie` | 0.127 mm | how much the two lines of a PCIe pair may differ by the layout guide |
| `LAY-28.sata` | 0.127 mm | how much the two lines of a SATA pair may differ by the layout guide |
| `LAY-28.hdmi` | 0.127 mm | how much the two lines of an HDMI pair may differ by the layout guide |
| `LAY-28.displayport` | 0.127 mm | how much the two lines of a DisplayPort pair may differ by the layout guide |
| `LAY-28.sgmii` | 0.127 mm | how much the two lines of an SGMII pair may differ by the layout guide |
| `LAY-28.ddr` | 0.508 mm | how much the two lines of a DDR clock or strobe may differ by the layout guide |
| `LAY-28.other` | 1.27 mm | how much the two lines of any other pair may differ before it is listed as a candidate |
| `LAY-28.spread` | 3 | how many times their usual distance the two lines are from each other where they count as apart |
| `LAY-28.apart` | 5 mm | how long the two lines may run apart in all before the pair is listed as a candidate |
| `LAY-28.breakout` | 6.35 mm | how far from a part the two lines may run apart |
| `LAY-28.uneven` | 1 mm | how much farther along one line than on the other a series part or a test point may be |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-28` reports on it.

### `lay-28_pair_lengths`

<div class="berc-sheet" markdown>
![The test schematic lay-28_pair_lengths](../../assets/schematics/lay-28_pair_lengths.svg#only-light){ width="1884" }
![The test schematic lay-28_pair_lengths](../../assets/schematics/lay-28_pair_lengths-dark.svg#only-dark){ width="1884" }
</div>

```text
  suggestion LAY-28 #7yb    /RT_TMDS_D0_P and /RT_TMDS_D0_N differ by 10 mm (59 ps), more than the 0.13 mm of the layout guide for HDMI; they run apart for 8.6 mm in all, first at x 134.5 y 167.6 (J7 to U6), the worst of 2 uneven pairs of HDMI
                            net /RT_TMDS_D0_N, net /RT_TMDS_D0_P, net /RT_TMDS_D1_N, net /RT_TMDS_D1_P
                            related: part J7, part U6
                            /RT_TMDS_D0_P = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /RT_TMDS_D0_N = 58 mm, 341 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /RT_TMDS_D1_P and /RT_TMDS_D1_N = differ by 6 mm (35 ps), more than the 25 ps for HDMI at its top rate (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 0.13 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            limit = 112 ps (datasheet TI TMDS181, switching characteristics, tRX_INTRA, for an HDMI input)
                            fast = the line D0+ of RT_TMDS (HDMI) (derived the interfaces of the board (NET-28))
                            fix: add length to the shorter line close to where the difference arises; keep the two lines side by side, around parts too
  suggestion LAY-28 #47t    /TMDS_D0_P and /TMDS_D0_N differ by 5 mm (29 ps), more than the 25 ps for HDMI at its top rate (J1 to U1), the worst of 3 uneven pairs of HDMI
                            net /TMDS_D0_N, net /TMDS_D0_P, net /TMDS_D1_N, net /TMDS_D1_P, net /TMDS_D2_N, net /TMDS_D2_P
                            related: part J1, part U1
                            /TMDS_D0_P = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /TMDS_D0_N = 53 mm, 312 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /TMDS_D1_P and /TMDS_D1_N = change their layer 0 times on /TMDS_D1_P and 2 on /TMDS_D1_N; they run apart for 19.4 mm in all, first at x 144.7 y 113 (pcb lay-28_pair_lengths.kicad_pcb)
                            /TMDS_D2_P and /TMDS_D2_N = run apart for 29.32 mm in all, first at x 150.17 y 119.33 (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 0.13 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            limit = 25 ps (datasheet HDMI limit for a source, 0.15 bit times, as in TI TMDS181, switching characteristics, tSK_INTRA)
                            rate = not known, counts as 6 Gbit/s (derived no speed in the project file, so the top rate of HDMI 2.0)
                            fast = the line D0+ of TMDS (HDMI) (derived the interfaces of the board (NET-28))
                            fix: add length to the shorter line close to where the difference arises; give both lines the same vias; keep the two lines side by side, around parts too
  suggestion LAY-28 #2zk    /USB_HOST_DP and /USB_HOST_DM differ by 3 mm (18 ps), more than the 1.27 mm of the layout guide for USB 2.0 (J2 to U2)
                            net /USB_HOST_DM, net /USB_HOST_DP
                            related: part J2, part U2
                            /USB_HOST_DP = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /USB_HOST_DM = 51 mm, 300 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 1.27 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            limit = 100 ps (datasheet USB 2.0 specification, 7.1.3 Cable Skew and table 7-12, TSKEW)
                            fast = the line D+ of USB_HOST (USB 2.0) (derived the interfaces of the board (NET-28))
                            fix: add length to the shorter line close to where the difference arises
  warning    LAY-28 #jwf    /SSTX_C_P and /SSTX_C_N have C1 and C2 4.99 mm apart along the way (J5 to U5)
                            net /SSTX_C_N, net /SSTX_C_P, net /SSTX_N, net /SSTX_P
                            related: part C1, part C2, part J5, part U5
                            /SSTX_C_P = 47.37 mm, 279 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /SSTX_C_N = 47.37 mm, 279 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /SSTX_C_P longer by = 6 mm to C1, -6 mm to U5 (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 0.13 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            fast = the line C+ of SSTX (USB 3) (derived the interfaces of the board (NET-28))
                            fix: place the series parts side by side
  warning    LAY-28 #dpd    /USB_AUX_DP and /USB_AUX_DM differ by 3 mm (18 ps), more than the 1.27 mm of the layout guide for USB 2.0; they have TP1 on /USB_AUX_DP alone at its place (J4 to U4)
                            net /USB_AUX_DM, net /USB_AUX_DP
                            related: part J4, part TP1, part U4
                            /USB_AUX_DP = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /USB_AUX_DM = 51 mm, 300 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 1.27 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            limit = 100 ps (datasheet USB 2.0 specification, 7.1.3 Cable Skew and table 7-12, TSKEW)
                            fast = the line D+ of USB_AUX (USB 2.0) (derived the interfaces of the board (NET-28))
                            rate = not known, and the limits are those of high speed (derived no speed in the project file, no usb_rate in the part data)
                            fix: add length to the shorter line close to where the difference arises; take the test points off, or place one on each line side by side
  warning    LAY-28 #dpm    /USB_LINK_DP and /USB_LINK_DM run apart for 35.2 mm in all, first at x 153.6 y 184.5 (J8 to U7)
                            net /USB_LINK_DM, net /USB_LINK_DP
                            related: part J8, part U7
                            /USB_LINK_DP = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            /USB_LINK_DM = 48 mm, 282 ps (pcb lay-28_pair_lengths.kicad_pcb)
                            layout guide = 1.27 mm (datasheet TI SPRAAR7J, High-Speed Interface Layout Guidelines, tables A-1 to A-7)
                            limit = 100 ps (datasheet USB 2.0 specification, 7.1.3 Cable Skew and table 7-12, TSKEW)
                            fast = the line D+ of USB_LINK (USB 2.0) (derived the interfaces of the board (NET-28))
                            rate = not known, and the limits are those of high speed (derived no speed in the project file, no usb_rate in the part data)
                            fix: keep the two lines side by side, around parts too
```

LAY-28 also fires on the test schematics of other checks: `lay-26_split_planes`, `lay-27_return_vias`, `lay-41_plane_edge`, `lay-45_stubs`.

<!-- berc:generated-end -->
