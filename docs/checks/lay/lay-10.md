# `LAY-10` Large pad with a full paste aperture

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout, board pads, board paste.

<!-- berc:facts-end -->

**Looks at.** Pad sizes, paste layer apertures and margins per pad.

**What it catches.** Large pads (exposed pads, screw pads, big SMD tabs) whose solder paste aperture covers nearly the whole pad instead of being split into a window-pane pattern. It also catches the opposite: paste openings too small for the stencil to release the paste.

**Why it matters.** A full aperture on a large pad prints far more solder than the joint needs. In reflow the excess floats the part (opens on the small pins around an exposed pad), voids, and squeezes out to bridge neighbours. TI's guidance for QFN exposed pads is 50 to 70 % paste coverage; a 1:1 aperture "results in excessive metal volume that can float the part".

Paste sticks to the walls of a small opening. When the walls are large against the pad below, part of the paste stays in the stencil and the joint gets too little solder. Two ratios say how well an opening prints: the area ratio is the area of the opening over the area of its walls, and the aspect ratio is its width over the thickness of the stencil.

**Example.** Screw pads printed with full paste wet up and almost short to their neighbours; less paste fixes it. The exposed pad of another part can need a little more paste instead: the paste on large pads is a choice to make per part, not a default.

**How to check.** For copper pads of `area` or more, read the paste layer: the pad's own opening, sized by the paste margin and ratio of the pad, its footprint or the board, or a paste-only pad inside it. One opening over more than `coverage` of the pad (80 %, a chosen value above the 50 to 70 % of SLUA271, as is the 4 mm² of `area`) is a finding, one per library footprint over all its placements; two or more openings are a window pane. Left out: parts with two equal pads (chip parts, diodes, power inductors), where the solder pulls both ends alike, the equal contacts of a connector, button or switch, whose leads press into the solder, their mounting and shield tabs (`MP`, `MP1`, `SH1`), and parts that are not fitted.

For small openings, take each paste opening of a fitted part with its margins and rounded corners, and compute both ratios for a stencil of `stencil` thickness. Openings below `area_ratio` or `aspect_ratio` are one finding per board. It lists the library footprints, the worst first, each with the thickest stencil that prints it. The default of 0.1 mm is the thinnest of the usual stencils (0.1 to 0.15 mm, SLUA271 §4.2), so set `stencil` to the one that the assembler uses. Openings that touch each other print as one and are left out, and so are custom shapes, whose area is not known.

The classic limit of IPC-7525 is an area ratio of 0.66, which was found with type 3 solder paste. Finer paste of type 4 or 5 prints down to 0.58, and a stencil with smooth walls down to 0.5. The default is 0.5, so that only openings below all of these limits are reported. Set `area_ratio` to 0.66 for an assembler who uses type 3 paste and a plain laser-cut stencil. The aspect ratio of 1.5 is the one that IPC-7525 and the stencil makers ask for.

**Fix.** Window-pane apertures for 50 to 70 % coverage on exposed pads (per the part's datasheet when it gives one), reduced and split apertures on screw and shield pads; no paste over thermal vias of 0.3 mm or larger unless the datasheet says so. Make small openings larger where the neighbouring pads leave room, or agree on a thinner or a stepped stencil with the assembler.

**References.** SLUA271 §4.4 (exposed-pad stencil design); KLC F4.4 (no paste over thermal vias of 0.3 mm or larger); SLUA271C §4.2 and §4.3 (stencil thickness, area and aspect ratio) ([ti.com](https://www.ti.com/lit/an/slua271/slua271.pdf)); J. Belmonte and others, *Determining Area Ratio Rule for Type 4 and Type 5 Solder Paste* (0.66 for type 3 paste, 0.58 for types 4 and 5) ([ipc.org](https://www.ipc.org/system/files/technical_resource/E10%26S33_01.pdf)); R. Miller Short, W. Coleman and J. Perault, Photo Stencil and Parmi, *Print Performance Studies Comparing Electroform and Laser-Cut Stencils* (0.5 for smooth walls) ([electronics.org](https://www.electronics.org/system/files/technical_resource/E15%26S04_01.pdf)); IPC-7525, *Stencil Design Guidelines*, whose ratios are cited by Siemens, *Stencil design considerations during library cell design* ([siemens.com](https://blogs.sw.siemens.com/electronic-systems-design/2023/10/31/stencil-design-considerations-during-library-cell-design/)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-10"]`, or for one run with `--set LAY-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-10.area` | 4 mm² | pad area from which a pad counts as large |
| `LAY-10.coverage` | 0.8 | share of the pad one paste opening may cover |
| `LAY-10.stencil` | 0.1 mm | thickness of the stencil that small openings are judged for |
| `LAY-10.area_ratio` | 0.5 | least area of an opening over the area of its walls: 0.5 for a stencil with smooth walls, 0.66 by the classic rule |
| `LAY-10.aspect_ratio` | 1.5 | least width of an opening over the thickness of the stencil |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-10` reports on it.

### `lay-10_large_pad_paste`

<div class="berc-sheet" markdown>
![The test schematic lay-10_large_pad_paste](../../assets/schematics/lay-10_large_pad_paste.svg#only-light){ width="1802" }
![The test schematic lay-10_large_pad_paste](../../assets/schematics/lay-10_large_pad_paste-dark.svg#only-dark){ width="1802" }
</div>

```text
  suggestion LAY-10 #me3    Fixture:ScrewPad_BoardOnly: one paste opening covers 100 % of pad 1 (28.3 mm²)
                            pad H9.1
                            paste = 100 % of pad 1 (28.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #hxr    Fixture:ScrewPad_M3 (H1): one paste opening covers 100 % of pad 1 (28.3 mm²)
                            part H1
                            paste = 100 % of pad 1 (28.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #npr    Fixture:Conn_1x02_OnePlate (J4): one paste opening covers 100 % of pad 1 (9.0 mm²)
                            part J4
                            paste = 100 % of pad 1 (9.0 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #a34    Fixture:QFN-2-1EP_Full (U1 and U5): one paste opening covers 100 % of pad 3 (7.3 mm²)
                            part U1, part U5
                            paste = 100 % of pad 3 (7.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
  suggestion LAY-10 #ftq    Fixture:QFN-2-1EP_OneOpening (U4): one paste opening covers 93 % of pad 3 (7.3 mm²)
                            part U4
                            paste = 93 % of pad 3 (7.3 mm²) (pcb lay-10_large_pad_paste.kicad_pcb)
                            coverage = at most 80 % (derived LAY-10 default)
                            fix: split the opening into window panes over 50 to 70 % of the pad, or as the part's datasheet says
```

### `lay-10_small_openings`

<div class="berc-sheet" markdown>
![The test schematic lay-10_small_openings](../../assets/schematics/lay-10_small_openings.svg#only-light){ width="2328" }
![The test schematic lay-10_small_openings](../../assets/schematics/lay-10_small_openings-dark.svg#only-dark){ width="2328" }
</div>

```text
  suggestion LAY-10 #p5p    paste openings too small for a stencil of 0.1 mm: Fixture:Balls_0.15mm (U1) pads 1, 2 and 3, at most 0.07 mm; Fixture:Leads_0.12mm (U2) pads 1, 2 and 3, at most 0.08 mm
                            part U1, part U2
                            width = 0.15 mm (pcb lay-10_small_openings.kicad_pcb)
                            area ratio = 0.37, at least 0.50 (derived LAY-10 default)
                            aspect ratio = 1.50, at least 1.50 (derived LAY-10 default)
                            stencil = 0.1 mm (derived LAY-10 default)
                            fix: make the openings larger where the neighbouring pads leave room, or agree on a thinner or a stepped stencil with the assembler
```

LAY-10 also fires on the test schematics of other checks: `lib-11_diode_polarity`, `lib-18_tabbed_footprint`, `lib-28_no_model_shown`, `lib-8_chip_pads`.

<!-- berc:generated-end -->
