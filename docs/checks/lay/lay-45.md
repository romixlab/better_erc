# `LAY-45` Stub on a fast net

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on TOOL-3, NET-37 |

**Data it needs:** graph, part classes, rails, values, layout, board pads, board nets, board copper.

<!-- berc:facts-end -->

**Looks at.** The fast nets (`NET-37`), clocks behind their series resistor too, and the copper that leaves the way between their parts.

**What it catches.** A branch to a test point, an unfitted part or a second load on a clock or a pair that is longer than a set limit.

**Why it matters.** The open end of a branch reflects the signal back into the line. At a quarter wavelength it takes the signal out altogether.

**Example.** A branch of 12 mm goes from USB D+ to a test point.

**How to check.** Take the way from the driver to the farthest chip, connector or series part, or the longest way between two of them where no driver is known, and measure each branch off it to its far end. A branch counts above a limit: 15 mil on the pairs of gigabit links; `pair_stub` on other pairs, 200 mil by the guide for USB 2.0; on a single line the track that takes 1/6 of the rise time. The rise time is the `rise_time` of the net in the project file, else the one in the part data of the driver, else the setting `rise_time`, and then the branch is only a candidate. A branch to a test point, to a part that is not fitted, to a resistor of more than 330 Ω, such as a pull resistor, or to nothing is a finding. One to a second load of a clock or a pair is a candidate; on other lines and on DDR it is left out. Also left out are branches that come back to the way, those that reach a pour, a capacitor, a resistor whose value does not read or a protection part (`LAY-30`), and those that leave at the pad at either end of the way. The longest branch of each net is reported, the two lines of a pair as one finding.

**Fix.** Route the line through the pad of the test point or the part, and keep options for other parts at the line.

**References.** TI SPRAAR7J, *High-Speed Interface Layout Guidelines*, 3.6: via stubs below 15 mil, and Appendix A: no stubs on pairs ([ti.com](https://www.ti.com/lit/an/spraar7j/spraar7j.pdf)); TI SWCA124, 2.13: stubs of USB below 200 mil; TI SNLA079D, 3: no stubs on the lines of a PHY; Howard Johnson, *How Close is Close Enough?* ([sigcon.com](http://www.sigcon.com/Pubs/edn/close.htm)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-45"]`, or for one run with `--set LAY-45.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-45.pair_stub` | 5.08 mm | the longest branch on a line of a differential pair of USB 2.0 speed or slower |
| `LAY-45.rise_time` | 1 ns | how long an edge takes at a driver whose part data and net state nothing; a branch of a single line that only this makes too long is a candidate |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-45` reports on it.

### `lay-45_stubs`

<div class="berc-sheet" markdown>
![The test schematic lay-45_stubs](../../assets/schematics/lay-45_stubs.svg#only-light){ width="1798" }
![The test schematic lay-45_stubs](../../assets/schematics/lay-45_stubs-dark.svg#only-dark){ width="1798" }
</div>

```text
  suggestion LAY-45 #xc0    a branch of 11.6 mm leaves /CLK_DNP at x 135 y 126 and goes to R1, which is not fitted; more than 8.6 mm reflects the signal
                            net /CLK_DNP
                            related: part R1
                            fast = the clock from X3.3 (derived the outputs of the clock parts (NET-37))
                            branch = 11.6 mm (pcb lay-45_stubs.kicad_pcb)
                            rise time = 300 ps (project lay-45_stubs.berc.toml nets./CLK_DNP.rise_time)
                            limit = 8.6 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: route the line through the pad, or move the part to the line
  suggestion LAY-45 #v8g    a branch of 11.6 mm leaves /CLK_PULL at x 135 y 211 and goes to R3; more than 8.6 mm reflects the signal
                            net /CLK_PULL
                            related: part R3
                            fast = the clock from X9.3 (derived the outputs of the clock parts (NET-37))
                            branch = 11.6 mm (pcb lay-45_stubs.kicad_pcb)
                            rise time = 300 ps (project lay-45_stubs.berc.toml nets./CLK_PULL.rise_time)
                            limit = 8.6 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: route the line through the pad, or move the part to the line
  suggestion LAY-45 #0qa    a branch of 11.3 mm leaves /CLK_SER_R at x 135 y 159 and goes to TP5; more than 8.6 mm reflects the signal
                            net /CLK_SER_R
                            related: part TP5
                            fast = the clock from X5.3 (derived the outputs of the clock parts (NET-37))
                            branch = 11.3 mm (pcb lay-45_stubs.kicad_pcb)
                            rise time = 300 ps (project lay-45_stubs.berc.toml nets./CLK_SER_R.rise_time)
                            limit = 8.6 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: route the line through the pad, or move the part to the line
  suggestion LAY-45 #0sq    a branch of 7.4 mm leaves /REF_P at x 130 y 111.1 and goes to TP1, the longest of /REF_N and /REF_P; more than 5.1 mm reflects the signal
                            net /REF_N, net /REF_P
                            related: part TP1, part TP2
                            fast = the clock from X1.4 (derived the outputs of the clock parts (NET-37))
                            branch = 7.4 mm (pcb lay-45_stubs.kicad_pcb)
                            limit = 5.1 mm (datasheet TI SWCA124, 2.13)
                            fix: route the line through the pad, or move the part to the line
  suggestion LAY-45 #f3f    a branch of 41 mm leaves /CLK_DEAD at x 120 y 199 and goes to nothing; more than 28.6 mm reflects the signal
                            net /CLK_DEAD
                            fast = the clock from X8.3 (derived the outputs of the clock parts (NET-37))
                            branch = 41 mm (pcb lay-45_stubs.kicad_pcb)
                            rise time = 1 ns (derived LAY-45 default)
                            limit = 28.6 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: remove the track that leads to nothing
  suggestion LAY-45 #8cv    a branch of 11.6 mm leaves /CLK_TWO at x 135 y 142 and goes to U5; more than 8.6 mm reflects the signal
                            net /CLK_TWO
                            related: part U5
                            fast = the clock from X4.3 (derived the outputs of the clock parts (NET-37))
                            branch = 11.6 mm (pcb lay-45_stubs.kicad_pcb)
                            rise time = 300 ps (project lay-45_stubs.berc.toml nets./CLK_TWO.rise_time)
                            limit = 8.6 mm, the way of 1/6 of the rise time (derived Johnson, How Close is Close Enough?)
                            fix: run the line through the pads of one part to the next, or give each load a driver of its own
```

<!-- berc:generated-end -->
