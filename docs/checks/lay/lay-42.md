# `LAY-42` Clock beside a line that leaves the board

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-37 |

**Missing:** a ground track with vias between the two nets, which takes most of the coupling away; a capacitor to ground at the connector, which filters the line too.

**Data it needs:** graph, part classes, values, rails, signal following, layout, board nets, board copper.

<!-- berc:facts-end -->

**Looks at.** The clocks and other fast nets (`NET-37`), and the lines of the connectors that a cable or a plug goes into, from the contact to the first filter: on behind a fuse, a link or a 0 Ω resistor, not behind a ferrite bead, an inductor or another resistor. Grounds and rails made on the board are left out.

**What it catches.** A fast net that runs close beside a line that leaves the board, with no filter in series between that line and the connector.

**Why it matters.** The noise couples into the line behind its filter and leaves on the cable, which is a good antenna.

**Example.** An SPI clock runs for 30 mm at 0.15 mm beside the filtered 24 V input.

**How to check.** For each pair of such nets add up the length where they run side by side closer than `gap`, also on layers over each other without copper between. Below `length` a pair is left out. A fast net of the same connector is left out too, also behind a resistor or a capacitor in series. The coupling grows with the length and falls with the distance, and TI SZZA009 gives no limit for either. These pairs are candidates with their figures: the 0.5 mm of `gap` and the 10 mm of `length` are chosen values. TI SPRAAR7J asks for at least 50 mil (1.27 mm) between a high-speed differential pair and a clock: a clock closer than that, on the same layer, to a USB, PCIe, SATA, HDMI, SGMII or MIPI pair of the connector is a suggestion. A USB 2.0 pair counts at 480 Mbit/s, by `speed` in the [project file](../../project-file.md) or `usb_rate` in the part data. A name for full speed on its nets or pins (`USB_FS`, `USBFS`, `OTG_FS`) counts where neither states it. Where its rate is not known the clock is a candidate. Other lines of the connector beside the same clock are a finding of their own, and a line on several connectors is one finding. A ground track between the two does not take a finding away. Tracks over each other need the distances of the stackup, and a zone without a current fill counts as copper between them, both with a note.

**Fix.** More distance, a ground track with vias between them, or another layer behind a plane.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, section 3.1 ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SZZA009, *PCB Design Guidelines For Reduced EMI*, section 2.4.1 ([ti.com](https://www.ti.com/lit/an/szza009/szza009.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-42"]`, or for one run with `--set LAY-42.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-42.gap` | 0.5 mm | the distance between the two tracks up to which they are listed |
| `LAY-42.length` | 10 mm | the shortest way side by side that counts |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-42` reports on it.

### `lay-42_clock_beside_cable`

<div class="berc-sheet" markdown>
![The test schematic lay-42_clock_beside_cable](../../assets/schematics/lay-42_clock_beside_cable.svg#only-light){ width="2780" }
![The test schematic lay-42_clock_beside_cable](../../assets/schematics/lay-42_clock_beside_cable-dark.svg#only-dark){ width="2780" }
</div>

```text
  suggestion LAY-42 #67w    /CLK_USB runs 24.17 mm beside /USB_DP on F.Cu, 0.8 mm away at x 118.14 y 125: the line leaves the board at J2 with no bead, inductor or resistor in series after that
                            net /CLK_USB, part J2
                            related: net /USB_DP
                            fast = the clock from X2.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 24.17 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            distance = 0.8 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            distance from a clock = 1.27 mm (datasheet TI SPRAAR7J, 3.1)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
  suggestion LAY-42 #egp    /CLK_IN runs 29.2 mm beside /VIN_FUSED on F.Cu, 0.2 mm away at x 118.1 y 107: the line leaves the board at J1 with no bead, inductor or resistor in series after that
                            net /CLK_IN, part J1
                            related: net /VIN_FUSED
                            fast = the clock from X1.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 29.2 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            distance = 0.2 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            gap = 0.5 mm (derived LAY-42 default)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
  suggestion LAY-42 #zrz    /CLK_UNDER runs 23.91 mm beside /SIG_C on In1.Cu, over or under it on F.Cu, 0.2 mm away at x 119.44 y 184: the line leaves the board at J5 with no bead, inductor or resistor in series after that
                            net /CLK_UNDER, part J5
                            related: net /SIG_C
                            fast = the clock from X6.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 23.91 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            distance = 0.2 mm (pcb lay-42_clock_beside_cable.kicad_pcb)
                            gap = 0.5 mm (derived LAY-42 default)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
```

### `lay-42_lines_and_pairs`

<div class="berc-sheet" markdown>
![The test schematic lay-42_lines_and_pairs](../../assets/schematics/lay-42_lines_and_pairs.svg#only-light){ width="2778" }
![The test schematic lay-42_lines_and_pairs](../../assets/schematics/lay-42_lines_and_pairs-dark.svg#only-dark){ width="2778" }
</div>

```text
  suggestion LAY-42 #kpj    /CLK_STEP runs 17.17 mm beside /USB_DP on F.Cu, 1 mm away at x 114.13 y 125: the line leaves the board at J3 with no bead, inductor or resistor in series after that
                            net /CLK_STEP, part J3
                            related: net /USB_DP
                            fast = the clock from X3.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 17.17 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance = 1 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance from a clock = 1.27 mm (datasheet TI SPRAAR7J, 3.1)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
  suggestion LAY-42 #9fq    /CLK_USB runs 17.75 mm beside /USB_DM on F.Cu, 1 mm away at x 110.14 y 124.35: the line leaves the board at J3 with no bead, inductor or resistor in series after that
                            net /CLK_USB, part J3
                            related: net /USB_DM
                            fast = the clock from X2.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 17.75 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance = 1 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance from a clock = 1.27 mm (datasheet TI SPRAAR7J, 3.1)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
  suggestion LAY-42 #n5g    /CLK_IN runs 17.3 mm beside /VIN on F.Cu, 0.2 mm away at x 118.03 y 107: the line leaves the board at J1 and J2 with no bead, inductor or resistor in series after that
                            net /CLK_IN, part J1, part J2
                            related: net /VIN
                            fast = the clock from X1.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 17.3 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance = 0.2 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            gap = 0.5 mm (derived LAY-42 default)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
  suggestion LAY-42 #wc5    /CLK_USB runs 32.25 mm beside /VBUS on F.Cu, 0.2 mm away at x 112.85 y 122.75: the line leaves the board at J3 with no bead, inductor or resistor in series after that
                            net /CLK_USB, part J3
                            related: net /VBUS
                            fast = the clock from X2.3 (derived the outputs of the clock parts (NET-37))
                            side by side = 32.25 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            distance = 0.2 mm (pcb lay-42_lines_and_pairs.kicad_pcb)
                            gap = 0.5 mm (derived LAY-42 default)
                            length = 10 mm (derived LAY-42 default)
                            fix: route the fast net farther from the line, put a ground track with vias between them, or move one of them behind a plane
```

<!-- berc:generated-end -->
