# `LAY-30` Protection part far from its connector or after the branch

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-37 |

**Missing:** a protection part that the line runs through, such as a port protector in series; the way over a pour, such as a supply input on a plane.

**Data it needs:** graph, part classes, values, rails, signal following, layout, board pads, board nets, board copper.

<!-- berc:facts-end -->

**Looks at.** The connectors that a cable or a plug goes into, and the first protection part on each of their lines: a TVS or zener diode or an ESD array with a path to ground, a varistor, a gas tube or a spark gap. A line goes on behind a fuse, a ferrite bead, an inductor, a link or a resistor below 1 kΩ, on the way with the least resistance from the contacts. A terminating resistor between two lines of the connector and a resistor that biases a line from a rail lead nowhere. The tracks between the contact, the protection part and the chips behind it.

**What it catches.** A protection part that the track reaches after the protected part, that hangs on a branch of the line, or that is nearer to the protected part than to the connector. A long track from the connector to the protection part, or from that part to ground, is listed as a candidate.

**Why it matters.** An ESD strike rises in less than a nanosecond. Each millimetre of track to the protection part or from it to ground adds about 1 nH and lifts the voltage that the protected pin sees. A protection part behind the chip protects nothing.

**Example.** A USB ESD array sits beside the MCU, 40 mm from the socket. The schematic is right, and the strike meets the MCU first.

**How to check.** Walk the net from the connector pin. The protection part has to be the first part met and its pad has to be on the way, not at the end of a branch. A branch counts from `branch` on, without the pad itself. TI asks that the protected part be much farther from the TVS than the TVS is from the connector: a warning only when the protected chip is nearer and the track from the connector is longer than `distance`. A track longer than `distance` alone is a candidate, and so is a ground pad with no via or pour within `ground` along its tracks. The sources give no lengths, they say "as near as the design rules allow": the 0.5 mm of `branch`, the 15 mm of `distance` and the 3 mm of `ground` are chosen values. Lines that run through a pour are left out, as the parts on it have no order. Ground is left out where its zones have no current fill.

**Fix.** Move the part to the connector, route the line through its pad, and put ground vias at its ground pad.

**References.** TI SLVA680A, *ESD Protection Layout Guide*, sections 2.1 to 2.4 ([ti.com](https://www.ti.com/lit/an/slva680a/slva680a.pdf)); ST AN5686, sections 2.2 and 4 ([st.com](https://www.st.com/resource/en/application_note/an5686-pcb-layout-tips-to-maximize-esd-protection-efficiency-stmicroelectronics.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-30"]`, or for one run with `--set LAY-30.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-30.branch` | 0.5 mm | the longest track from the line to the pad of a protection part beside it |
| `LAY-30.distance` | 15 mm | the track from the connector to the protection part from which it is listed |
| `LAY-30.ground` | 3 mm | the track from the ground pad of a protection part to a via or a pour from which it is listed |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-30` reports on it.

### `lay-30_line_resistors`

<div class="berc-sheet" markdown>
![The test schematic lay-30_line_resistors](../../assets/schematics/lay-30_line_resistors.svg#only-light){ width="2745" }
![The test schematic lay-30_line_resistors](../../assets/schematics/lay-30_line_resistors-dark.svg#only-dark){ width="2745" }
</div>

```text
  warning    LAY-30 #gjn    D6 comes 4.3 mm of track after R5 on /SER_IN from J4: a strike gets to R5 first
                            part D6, part J4
                            related: net /SER_IN, part R5
                            track from the connector = 21.4 mm (pcb lay-30_line_resistors.kicad_pcb)
                            branch = 0.5 mm (derived LAY-30 default)
                            fix: place the protection part right at the connector and run each line from the contact through its pad and on to the protected part
```

### `lay-30_protection_order`

<div class="berc-sheet" markdown>
![The test schematic lay-30_protection_order](../../assets/schematics/lay-30_protection_order.svg#only-light){ width="2767" }
![The test schematic lay-30_protection_order](../../assets/schematics/lay-30_protection_order-dark.svg#only-dark){ width="2767" }
</div>

```text
  warning    LAY-30 #bv9    D2 comes 9.1 mm of track after U2 on /AFTER from J2: a strike gets to U2 first
                            part D2, part J2
                            related: net /AFTER, part U2
                            track from the connector = 27.4 mm (pcb lay-30_protection_order.kicad_pcb)
                            branch = 0.5 mm (derived LAY-30 default)
                            fix: place the protection part right at the connector and run each line from the contact through its pad and on to the protected part
  warning    LAY-30 #3w4    D3 hangs on a branch of 2.7 mm off /BRANCH between J3 and U3: the line should run through its pad
                            part D3, part J3
                            related: net /BRANCH, part U3
                            track from the connector = 11.4 mm (pcb lay-30_protection_order.kicad_pcb)
                            branch = 0.5 mm (derived LAY-30 default)
                            fix: place the protection part right at the connector and run each line from the contact through its pad and on to the protected part
  warning    LAY-30 #1y3    D4 on /FAR is 37.4 mm of track from J4 and only 4 mm from U4, which it protects
                            part D4, part J4
                            related: net /FAR, part U4
                            track from the connector = 37.4 mm (pcb lay-30_protection_order.kicad_pcb)
                            distance = 15 mm (derived LAY-30 default)
                            fix: place the protection part right at the connector and run each line from the contact through its pad and on to the protected part
  warning    LAY-30 #4n7    D8 hangs on a branch of 9.8 mm off /LINE_A and /LINE_B between J8 and U8: the line should run through its pad
                            part D8, part J8
                            related: net /LINE_A, net /LINE_B, part U8
                            track from the connector = 37.7 mm (pcb lay-30_protection_order.kicad_pcb)
                            branch = 0.5 mm (derived LAY-30 default)
                            fix: place the protection part right at the connector and run each line from the contact through its pad and on to the protected part
  warning    LAY-30 #v92    D5 on /LISTED is 21.4 mm of track from J5: a strike passes all of it before it is clamped
                            part D5, part J5
                            related: net /LISTED
                            track from the connector = 21.4 mm (pcb lay-30_protection_order.kicad_pcb)
                            distance = 15 mm (derived LAY-30 default)
                            fix: move the protection part to the connector, as close as the board's rules allow
  warning    LAY-30 #mrq    D6 reaches /GND over 6.4 mm of track before the first via or pour: each millimetre adds to the clamped voltage
                            part D6
                            related: net /GND
                            track to ground = 6.4 mm (pcb lay-30_protection_order.kicad_pcb)
                            ground = 3 mm (derived LAY-30 default)
                            fix: put vias to the ground plane right at the ground pad of the protection part
```

<!-- berc:generated-end -->
