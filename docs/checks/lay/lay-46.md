# `LAY-46` Hole does not fit the lead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, IMP-20 |

**Missing:** lead sizes from part data, for a part without a 3D model; holes without plating for plastic pegs.

**Data it needs:** graph, layout, board library, board pads, board drills, libraries.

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

## Settings

Set them in the project file under `[checks."LAY-46"]`, or for one run with `--set LAY-46.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |
| `LAY-46.room_min` | 0.15 mm | how much wider than a round lead its finished hole is at least (IPC-2222, level C) |
| `LAY-46.room_max` | 0.7 mm | how much wider than the lead, by its corners, the finished hole is at most (IPC-2222, level A and B) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-46` reports on it.

### `lay-46_holes_and_leads`

<div class="berc-sheet" markdown>
![The test schematic lay-46_holes_and_leads](../../assets/schematics/lay-46_holes_and_leads.svg#only-light){ width="1495" }
![The test schematic lay-46_holes_and_leads](../../assets/schematics/lay-46_holes_and_leads-dark.svg#only-dark){ width="1495" }
</div>

```text
  error      LAY-46 #ppd    J1 (Fixture:Terminal_Hole1.5mm): the lead of pads 1 and 2 is 1.83 mm across and does not go into the hole of 1.5 mm
                            part J1
                            hole = 1.5 mm (pcb lay-46_holes_and_leads.kicad_pcb)
                            lead = 1.83 mm (derived the 3D model of the footprint, cut between the two faces of the board)
                            fix: the hole that the datasheet recommends, or the right 3D model if its leads are wrong
                            input in1:808c57ed7a5457fb
  warning    LAY-46 #1ne    J3 (Fixture:Terminal_ThinPins): the hole of pads 1 and 2 is 1.5 mm wide, 0.8 mm more than its lead of 0.7 mm across
                            part J3
                            hole = 1.5 mm (pcb lay-46_holes_and_leads.kicad_pcb)
                            lead = 0.7 mm (derived the 3D model of the footprint, cut between the two faces of the board)
                            room_max = 0.7 mm (derived LAY-46 default)
                            fix: the hole that the datasheet recommends, so that the part stands straight and the solder fills the hole
                            input in1:0e7c46b78aa370ef
  warning    LAY-46 #nwp    J4 (Fixture:Terminal_ShortPins): the lead of pads 1 and 2 ends 1.2 mm below the face of a board of 1.6 mm
                            part J4
                            hole = 1 mm (pcb lay-46_holes_and_leads.kicad_pcb)
                            lead = 0.9 mm (derived the 3D model of the footprint, cut between the two faces of the board)
                            reach = 1.2 mm (derived the 3D model of the footprint, cut between the two faces of the board)
                            board = 1.6 mm (pcb lay-46_holes_and_leads.kicad_pcb)
                            fix: a part with longer leads or a thinner board, unless the lead is meant to end in the hole
                            input in1:74f3cdadb6f2aa79
```

<!-- berc:generated-end -->
