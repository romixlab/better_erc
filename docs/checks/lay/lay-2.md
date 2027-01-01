# `LAY-2` Part or test point outside its area

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** KiCad's placement rule areas (by sheet, component class or group), limits on the height of parts in an area.

**Data it needs:** part classes, layout, board positions.

<!-- berc:facts-end -->

**Looks at.** The parts and test points on the board, the rule areas of the KiCad board file, and the areas in the project file.

**What it catches.** Parts outside the area meant for them (components in the enclosure's keep-out, a connector not at the edge it must reach), test points outside the area the bed-of-nails fixture can probe, and anything placed in a forbidden zone (under a heatsink, in the clamping strip, under a label).

**Why it matters.** Mechanical constraints are invisible in the schematic and often only half known to the layout tool: a part 1 mm into the screw boss area is found when the board does not go into its housing. Test points outside the probe grid make the test fixture more expensive or impossible.

**Example.** A 6.5 mm tall electrolytic placed under the area where the enclosure lid has a 4 mm rib: the board passes DRC, the lid does not close. Or a test point placed on the bottom side under a connector body where no probe can reach it.

**How to check.** Two things are looked at without any setting: a fitted part whose courtyard or pads reach into a KiCad rule area with "Keep out footprints". An area on `B.Cu` is only for the parts on the bottom. A part that only touches the edge of an area (up to 0.05 mm) is not reported, nor is a footprint in an area that it brings itself.

The project file says which parts belong in an area, and which have to stay out of one:

```toml
[checks."LAY-2"]
inside = "TP* in Probe field; J1, J2 in 10,10 to 90,25"
outside = "C* in Heatsink"
```

Each entry has the form `PARTS in AREA`, and `;` separates the entries. The parts are designators, and a `*` at the end stands for any ending. The area is the name of a zone or rule area of the board, or a rectangle between two corners in mm, as KiCad shows them with the page origin. A rule area that forbids nothing is enough to draw one.

- `inside`: the centre of every pad has to lie in the area. An area on one outer copper layer also asks for that side: a test point needs its pad there, any other part its body.
- `outside`: the courtyard and the pads have to stay out of the area.

A placement file states neither courtyards nor pads, and no zones, so an area is a rectangle then, in the coordinates of that file. `inside` goes by the position of the part. `outside` also counts the body, with its size from the part data or the package name: a part is in the area when a circle of half the body's width around its position reaches into it.

An entry whose area is not on the board, and a designator that no part has, are named in a note. The parts that are wrong about one area are one finding. The check does not read KiCad's placement rule areas, which arrange parts by sheet, and it knows no heights: for a lid with a rib, draw the rib as a rule area.

**Fix.** Move the part. Draw the mechanical limits into the board as rule areas before placement, so that KiCad's DRC enforces them too.

**References.** KiCad PCB "Rule areas (keepouts)" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#pcb-rule-areas)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-2"]`, or for one run with `--set LAY-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-2.inside` | unset | which parts must be in which area, as `PARTS in AREA; PARTS in AREA`: designators separated by commas, a `*` at the end stands for any ending; the area is the name of a zone or rule area of the board, or a rectangle in mm (`10,10 to 90,60`) |
| `LAY-2.outside` | unset | which parts must stay out of which area, written the same way |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-2` reports on it.

### `lay-2_areas`

<div class="berc-sheet" markdown>
![The test schematic lay-2_areas](../../assets/schematics/lay-2_areas.svg#only-light){ width="938" }
![The test schematic lay-2_areas](../../assets/schematics/lay-2_areas-dark.svg#only-dark){ width="938" }
</div>

```text
  warning    LAY-2 #8kd     R1 in the rule area Rib, which allows no footprints
                            part R1
                            area = the rule area Rib, footprints not allowed (pcb lay-2_areas.kicad_pcb)
                            R1 position = x 160 y 130, top (pcb lay-2_areas.kicad_pcb)
                            fix: move the parts out of the area, or correct the area where it is drawn too large
                            input in1:36c4e81af77a50c6
  warning    LAY-2 #4qf     TP10 in the area 102,143 to 106,147, which the project file keeps free of them
                            part TP10
                            area = TP1* outside 102,143 to 106,147 (project lay-2_areas.berc.toml LAY-2.outside)
                            TP10 position = x 104 y 145, top (pcb lay-2_areas.kicad_pcb)
                            fix: move the parts out of it, or correct `LAY-2.outside`
                            input in1:3ca73772cea91635
  warning    LAY-2 #6kd     TP7, TP9 and TP10 outside the area Probe field, where the project file wants them
                            part TP7, part TP9, part TP10
                            area = TP* inside Probe field (project lay-2_areas.berc.toml LAY-2.inside)
                            TP7 position = x 130 y 130, bottom (pcb lay-2_areas.kicad_pcb)
                            TP9 position = x 100 y 145, top (pcb lay-2_areas.kicad_pcb)
                            TP10 position = x 104 y 145, top (pcb lay-2_areas.kicad_pcb)
                            fix: move the parts into it, or correct `LAY-2.inside`
                            input in1:8c95b8e8fb35445b
```

<!-- berc:generated-end -->
