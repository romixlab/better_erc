# `LAY-40` Part, via or copper step in a flex bend

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The bends and the stiffeners of a flexible board as the project file states them ([`bends` and `stiffeners`](../../project-file.md#say-where-a-flex-board-bends)), and the pads, vias and tracks in each bend.

**What it catches.** A part, a via or a stiffener in a bend, a track that changes its width or does not cross at a right angle there, and a bend radius too small for the thickness and the number of copper layers.

**Why it matters.** All strain of the bend gathers at a step in the copper or the thickness. The track cracks there, after some bends or at once. The barrel of a via and the solder joints of a part cannot stretch at all.

**Example.** The edge of a stiffener and a via sit in the bend line of a two-layer flex.

**How to check.** A board file is flat and does not say where the board will be bent, so the project file states each bend: its line, its inside radius and its angle. Without `[bends]` the check does not run. A bend takes a strip of the board on both sides of its line, as wide as the arc in the middle of the thickness, or as `width` says. Each kind of problem is one finding for a bend:

- A part is in the bend when one of its pads is, or when it stands across the bend with pads on both sides.
- A via counts when its ring reaches into the strip.
- A stiffener counts when any of it lies in the strip. One that ends right where the bend begins is fine.
- A track counts when its middle line runs more than `angle` off a right angle to the bend line, or when it joins a track of another width inside the strip. These two findings are warnings. The 5° of `angle` are a chosen value.
- The radius is held against the thickness: 6 times for a fixed bend with one or two copper layers and 12 times with more; 100, 150 and 200 times for a bend that moves in use, with one, two and more layers. Published guides do not agree on these multiples. These are the lowest ones that the references below give, so set `ratio` when the maker of the board asks for more, or allows less. A bend without `flexing` is judged as a fixed one. Without `thickness` the radius is not judged, and a note says so. Without `layers`, the layers with copper in the bend are counted. Zones without a current fill may add layers: when the radius is enough only without them, it is not judged, and a note says so.

Zones poured across a bend are not reported. A hole without plating is no finding either.

**Fix.** Move the features out of the bend, cross it at a right angle with an even width, and use rounded corners.

**References.** IPC-2223, *Sectional Design Standard for Flexible and Rigid-Flexible Printed Boards*, as quoted by two guides: Cadence, *Rigid-Flex PCB Design Review Checklist*, sections 1.1, 1.2 and 2.5 ([cadence.com](https://www5.cadence.com/rs/070-BII-206/images/Rigid_Flex_Checklist-web.pdf)), and JLCPCB, *Flex PCB Bend Radius* ([jlcpcb.com](https://jlcpcb.com/blog/flex-pcb-bend-radius)), which gives 10 times for a fixed bend with one or two layers and 20 times with more.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
