# `LAY-2` Part or test point outside its area

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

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

An entry whose area is not on the board, and a designator that no part has, are named in a note. The parts that are wrong about one area are one finding. The check does not read KiCad's placement rule areas, which arrange parts by sheet, and it knows no heights: for a lid with a rib, draw the rib as a rule area.

**Fix.** Move the part. Draw the mechanical limits into the board as rule areas before placement, so that KiCad's DRC enforces them too.

**References.** KiCad PCB "Rule areas (keepouts)" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#pcb-rule-areas)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
