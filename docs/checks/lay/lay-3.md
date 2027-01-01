# `LAY-3` Courtyard missing or uneven around its part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** connectors, switches and batteries, whose mating space is not known; the fix mode that draws the courtyard.

**Data it needs:** graph, part classes, layout, board pads, board courtyard, board library, libraries.

<!-- berc:facts-end -->

**Looks at.** Courtyards, pads and 3D body outlines per footprint.

**What it catches.** A courtyard that is not an even margin around the part: tight on one side, generous on another, or so small that a pad reaches out of it. A missing courtyard is `LIB-12`, and a 3D body that reaches out of the courtyard is `LIB-23`.

**Why it matters.** Courtyard overlap is what DRC uses to keep parts apart; a courtyard that is too small lets parts touch, one that is too large forces needless space or gets ignored. Courtyards drawn by hand around imported footprints are often just the pad outline, which ignores an overhanging body (an inductor wider than its pads, a connector with a latch).

**Example.** A 5x5 mm shielded inductor on a footprint whose courtyard was drawn around its 4.5 mm pad span only: a 0402 decoupling capacitor placed against the courtyard ends up under the inductor's body edge. KLC asks for 0.25 mm around the combined body and pads.

**How to check.** The check needs the 3D model files, so it runs with `[libraries] read = "yes"` in the project file. For each library footprint it takes the box around the pads and all shown 3D models, and the box around the drawn courtyard. A finding is one of two faults:

- A pad reaches out of the courtyard by more than 0.05 mm.
- The largest margin of the four sides is more than `uneven` (0.5 mm, a chosen value) above the smallest one.

The sides are named as the library file draws the footprint. Left alone are footprints with a model that is not read (VRML, a missing file) or that is not over the pads, those that bring a rule area (an antenna), connectors, switches and batteries (their courtyard may hold space for the other half), and parts of unknown class.

**Fix.** Redraw the courtyard: 0.25 mm around body and pads (0.15 mm for parts under 1.5 mm, 0.5 mm for connectors, canned capacitors and crystals, 1.0 mm for BGAs), plus mating space for connectors.

**References.** KLC F5.3 (courtyard layer requirements); IPC-7351B, *Generic Requirements for Surface Mount Design and Land Pattern Standard* (courtyard excess), by title.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-3"]`, or for one run with `--set LAY-3.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-3.uneven` | 0.5 mm | how much more room a courtyard may leave on one side of the part than on another |
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-3` reports on it.

### `lay-3_uneven_courtyards`

<div class="berc-sheet" markdown>
![The test schematic lay-3_uneven_courtyards](../../assets/schematics/lay-3_uneven_courtyards.svg#only-light){ width="1091" }
![The test schematic lay-3_uneven_courtyards](../../assets/schematics/lay-3_uneven_courtyards-dark.svg#only-dark){ width="1091" }
</div>

```text
  warning    LAY-3 #j2a     Fixture:L_Uneven (L1, L2): the courtyard is uneven around body and pads: 0.5 mm on the left, 1.5 mm on the right, 0.5 mm on the top, 0.5 mm on the bottom
                            part L1, part L2
                            courtyard = the courtyard is uneven around body and pads: 0.5 mm on the left, 1.5 mm on the right, 0.5 mm on the top, 0.5 mm on the bottom (pcb lay-3_uneven_courtyards.kicad_pcb)
                            uneven = 0.5 mm (derived LAY-3 default)
                            fix: draw the courtyard in the library with the same margin around body and pads (0.25 mm for most parts), and update the board from the library
                            input in1:75fe076e55773b9e
  warning    LAY-3 #e7v     Fixture:L_Pads_Out (L6): the pads reach out of the courtyard by 0.35 mm on the left, 0.35 mm on the right
                            part L6
                            courtyard = the pads reach out of the courtyard by 0.35 mm on the left, 0.35 mm on the right (pcb lay-3_uneven_courtyards.kicad_pcb)
                            uneven = 0.5 mm (derived LAY-3 default)
                            fix: draw the courtyard in the library with the same margin around body and pads (0.25 mm for most parts), and update the board from the library
                            input in1:7a6fdbe361a71408
```

<!-- berc:generated-end -->
