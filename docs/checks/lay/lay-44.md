# `LAY-44` Long fast line without termination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, NET-37 |

**Data it needs:** graph, part classes, rails, values, layout, board pads, board nets, board copper.

<!-- berc:facts-end -->

**Looks at.** The single-ended fast nets (`NET-37`) that stay on the board, the length of their tracks, and the resistors, beads and coils on them.

**What it catches.** A fast net without a series or end resistor that is longer than the edge rate of its driver allows.

**Why it matters.** When the edge is shorter than the way there and back, the line rings. A receiver of a clock may see two edges instead of one.

**Example.** A 100 MHz clock runs over 150 mm of track with no series resistor.

**How to check.** Take the longest way from the pin that drives the net to a chip on it, over a 0 Ω resistor too. It is a finding where the way there and back takes longer than the rise time: the `rise_time` of the net in the project file, else the one in the part data of the driver. Where neither states it, the setting `rise_time` stands in for it and the line is a candidate; its 1 ns is a typical value of a CMOS clock output. Where the interface has a length limit of its own, a longer track is a finding too. Where no driver is known, the longest way between any two chips counts, over a 0 Ω resistor too. A net counts as terminated with a resistor of up to 330 Ω on it, a bead or a coil, and with a resistor whose value does not read. Differential pairs, DDR, which is terminated inside its chips, and lines to a connector, which may be terminated on the other board, are left out. Lines between the same two chips are one finding.

**Fix.** A series resistor at the driver, a slower drive setting, or a shorter track.

**References.** Howard Johnson, *How Close is Close Enough?* ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)); TI SZZA009, 2.4.3: when a line needs a termination; ST AN5419, 9.4, SDMMC and Octo-SPI: terminate above 120 mm; TI SNLA079D, *AN-1469 PHYTER Design & Layout Guide*: MII and RMII lines below 6 inches ([ti.com](https://www.ti.com/lit/an/snla079d/snla079d.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-44"]`, or for one run with `--set LAY-44.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-44.rise_time` | 1 ns | how long an edge takes at a driver whose part data and net state nothing; a line that only this makes too long is a candidate |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-44` reports on it.

### `lay-44_long_lines`

<div class="berc-sheet" markdown>
![The test schematic lay-44_long_lines](../../assets/schematics/lay-44_long_lines.svg#only-light){ width="1403" }
![The test schematic lay-44_long_lines](../../assets/schematics/lay-44_long_lines-dark.svg#only-dark){ width="1403" }
</div>

```text
  suggestion LAY-44 #ca1    /CLK_LONG has no termination, and the track of /CLK_LONG from X1.3 to U1.3 is 105 mm long, more than 85.4 mm
                            net /CLK_LONG
                            related: pin U1.3, pin X1.3
                            fast = the clock from X1.3 (derived the outputs of the clock parts (NET-37))
                            track = 105 mm (pcb lay-44_long_lines.kicad_pcb)
                            rise time = 1 ns (partdb builtin:sitime/sit8008b.toml SiT8008B)
                            limit = 85.4 mm, there and back in the rise time (derived the delay of the track)
                            fix: put a series resistor at the driver, choose a slower drive setting, or shorten the track
  suggestion LAY-44 #1dr    /CLK_STATED has no termination, and the track of /CLK_STATED from X4.3 to U4.3 is 60 mm long, more than 42.9 mm
                            net /CLK_STATED
                            related: pin U4.3, pin X4.3
                            fast = the clock from X4.3 (derived the outputs of the clock parts (NET-37))
                            track = 60 mm (pcb lay-44_long_lines.kicad_pcb)
                            rise time = 500 ps (project lay-44_long_lines.berc.toml nets./CLK_STATED.rise_time)
                            limit = 42.9 mm, there and back in the rise time (derived the delay of the track)
                            fix: put a series resistor at the driver, choose a slower drive setting, or shorten the track
  suggestion LAY-44 #75a    /SIG_A has no termination, and the track of /SIG_A from U9.3 to U10.3 is 78.4 mm long, more than 51.5 mm
                            net /SIG_A
                            related: part R4, pin U9.3, pin U10.3
                            fast = 50 MHz by the project file (project lay-44_long_lines.berc.toml nets./SIG_A.speed)
                            track = 78.4 mm (pcb lay-44_long_lines.kicad_pcb)
                            rise time = 600 ps (project lay-44_long_lines.berc.toml nets./SIG_A.rise_time)
                            limit = 51.5 mm, there and back in the rise time (derived the delay of the track)
                            fix: give R4 the value of a series termination if it stands at the driver, choose a slower drive setting, or shorten the track
  suggestion LAY-44 #jez    /CLK_GUESSED has no termination, and the track of /CLK_GUESSED from X2.3 to U2.3 is 105 mm long, more than 85.4 mm
                            net /CLK_GUESSED
                            related: pin U2.3, pin X2.3
                            fast = the clock from X2.3 (derived the outputs of the clock parts (NET-37))
                            track = 105 mm (pcb lay-44_long_lines.kicad_pcb)
                            rise time = 1 ns (derived LAY-44 default)
                            limit = 85.4 mm, there and back in the rise time (derived the delay of the track)
                            fix: put a series resistor at the driver, choose a slower drive setting, or shorten the track
  suggestion LAY-44 #cd0    /CLK_LINK has no termination, and the track of /CLK_LINK from X3.3 to U3.3 is 103.4 mm long, more than 85.8 mm
                            net /CLK_LINK
                            related: part R1, pin U3.3, pin X3.3
                            fast = the clock from X3.3 (derived the outputs of the clock parts (NET-37))
                            track = 103.4 mm (pcb lay-44_long_lines.kicad_pcb)
                            rise time = 1 ns (derived LAY-44 default)
                            limit = 85.8 mm, there and back in the rise time (derived the delay of the track)
                            fix: give R1 the value of a series termination if it stands at the driver, choose a slower drive setting, or shorten the track
```

LAY-44 also fires on the test schematics of other checks: `lay-29_bus_lengths`, `lay-45_stubs`.

<!-- berc:generated-end -->
