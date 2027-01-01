# `LAY-42` Clock beside a line that leaves the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, NET-37 |

<!-- berc:facts-end -->

**Looks at.** The clocks and other fast nets (`NET-37`), and the lines of the connectors that a cable or a plug goes into, from the contact to the first filter: on behind a fuse, a link or a 0 Ω resistor, not behind a ferrite bead, an inductor or another resistor. Grounds and rails made on the board are left out.

**What it catches.** A fast net that runs close beside a line that leaves the board, with no filter in series between that line and the connector.

**Why it matters.** The noise couples into the line behind its filter and leaves on the cable, which is a good antenna.

**Example.** An SPI clock runs for 30 mm at 0.15 mm beside the filtered 24 V input.

**How to check.** For each pair of such nets add up the length where they run side by side closer than `gap`, also on layers over each other without copper between. Below `length` a pair is left out. A fast net of the same connector is left out too, also behind a resistor or a capacitor in series. The coupling grows with the length and falls with the distance, and TI SZZA009 gives no limit for either. These pairs are candidates with their figures: the 0.5 mm of `gap` and the 10 mm of `length` are chosen values. TI SPRAAR7J asks for at least 50 mil (1.27 mm) between a high-speed differential pair and a clock: a clock closer than that, on the same layer, to a USB, PCIe, SATA, HDMI, SGMII or MIPI pair of the connector is a suggestion. A USB 2.0 pair counts at 480 Mbit/s, by `speed` in the [project file](../../project-file.md) or `usb_rate` in the part data. A name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`) counts where neither states it. Where its rate is not known the clock is a candidate. Other lines of the connector beside the same clock are a finding of their own, and a line on several connectors is one finding. A ground track between the two does not take a finding away. Tracks over each other need the distances of the stackup, and a zone without a current fill counts as copper between them, both with a note.

**Fix.** More distance, a ground track with vias between them, or another layer behind a plane.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 3.1 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SZZA009, *PCB Design Guidelines For Reduced EMI*, section 2.4.1 ([ti.com](https://www.ti.com/lit/an/szza009/szza009.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
