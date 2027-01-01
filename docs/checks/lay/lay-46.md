# `LAY-46` Hole does not fit the lead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, IMP-20 |

<!-- berc:facts-end -->

**Looks at.** The plated holes of through-hole parts, the leads of their 3D models, and the thickness of the board. The models are read when the project file sets `read = "yes"` under `[libraries]`.

**What it catches.** A finished hole too tight or too loose for its lead, and a lead too short for the board. It is an error when the lead does not go in, and a warning when the room around it is wrong. A lead that ends inside the board is a candidate: some leads for solder paste in the hole are made that short.

**Why it matters.** A lead that does not fit stops the assembly. One with too little room around it gets no solder up the barrel, and one with too much lets the part stand askew.

**Example.** A terminal block with square pins of 1.3 mm, 1.84 mm across, on holes of 1.5 mm.

**How to check.** The 3D model is cut at five levels between the two faces of the board. At each level the outline around the middle of a hole is the lead, and its width is the narrowest hole that it goes into: for a square pin in a round hole the circle through its corners. The narrowest level decides whether the lead goes in, the widest whether it is loose. Each fault is one finding for a library footprint, over all its parts.

A finished hole is at least `room_min` (0.15 mm) wider than a round lead and at most `room_max` (0.7 mm) wider than any lead. These are the limits of IPC-2222: 0.25, 0.20 and 0.15 mm at least for the levels A, B and C, and 0.7 mm at most for A and B. A lead with corners is not held against `room_min`: it touches the hole at its corners only and the solder rises beside its flats, such as around the 0.64 mm square pins of a header, 0.91 mm across, in the usual holes of 1 mm.

Nothing is said of a footprint with a shown model that is missing or only partly read, of a hole without a lead around its middle (`LIB-24`), and where the body of the part stands in the board around several holes. Vias and press-fit pins are left out. Tabs of a shell and mounting pegs count only when they do not go in.

**Fix.** Change the hole in the footprint to the recommended one of the datasheet.

**References.** IPC-2222, *Sectional Design Standard for Rigid Organic Printed Boards*, table of the hole diameter for a lead, as quoted by [Circuitnet](https://www.circuitnet.com/board-talk/54506.html) and [PCB Libraries](https://www.pcblibraries.com/forum/topic2586.html); Altair PollEx DFA, *Lead to Hole* and *Lead Length*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
