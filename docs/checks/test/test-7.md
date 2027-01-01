# `TEST-7` Test point too small or too close for its probe

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on a layout import (none yet), `CFG-2` |

**Data it needs:** graph, part classes, layout, board pads, board mask.

<!-- berc:facts-end -->

**Looks at.** The pads of the test points on the board (width, spacing, mask layers), the vias in them, the bodies of the parts around them, the height of the parts by their 3D models, and what probes them, from the project file.

**What it catches.** Test pads narrower than the probe needs, test points of different nets closer to each other than the probe allows, test pads under solder mask, and, for a fixture, test points beside a tall part, too close to the body of any part, or with an open via hole in the pad.

**Why it matters.** A test point the fixture cannot hit reliably is worse than none: it gives intermittent failures on good boards. Spring probes on a bed of nails need pad size and pitch matched to the probe type; flying probes allow less but still have limits. Hand probing at the bench needs a pad large enough not to slip onto the neighbour.

**Example.** 0.6 mm test pads at 1.27 mm pitch next to a 6 mm tall electrolytic on a board meant for a bed-of-nails fixture with standard 2.54 mm probes: half the pads need the expensive fine-pitch probes and two cannot be reached.

**How to check.** `probe` says what the test points are for. For a probe held by `hand`, the default, a pad narrower than `hand_pad` (0.5 mm) and a gap between two pads smaller than `hand_gap` (0.3 mm) are findings; both are chosen values. For a `fixture`, the limits are `fixture_pad` for the width and `fixture_spacing` between centres; the defaults are PCBCart's guideline (1.0 mm pads preferred, 0.9 mm acceptable, 2.54 mm spacing). Test points on one net, or on opposite sides, may be close. Test points too close to each other are one finding for each group. A test point with no mask opening is a finding with any probe. For a `fixture`, a test point whose centre is closer than `tall_gap` (2.54 mm, a chosen value) to a part higher than `tall_part` on its side is a finding too, one for each tall part. Its pad has to keep `raised_gap` as well. The limit of 5 mm is PCBCart's. Heights come from the 3D models of the footprints, so this part runs only with `read = "yes"` under `[libraries]`; a part without a readable STEP model is not held to these two limits.

For a `fixture`, the gap between a test pad and the body of any other part on its side has to be `body_gap` (1.0 mm), and `raised_gap` (2.0 mm) for a part higher than `raised_part` (2.6 mm) by its 3D model. The body is the outline of the fab drawing or the box around that, without a drawing the box around the 3D model. Of a part with neither, only a test point inside its courtyard is a finding. A surface-mount test pad with an open via hole wider than `via_hole` (0.36 mm) in it is a finding as well: the tip of the needle goes into the hole, and a vacuum fixture leaks there. A via that is filled, capped or plugged is right. Where the board file does not say how the hole is closed, which KiCad writes from version 10 on, a note names the test points. These limits are those of the in-circuit test guide below.

**Fix.** Bigger pads, more spacing, test points away from tall parts and bodies, no open vias in them, mask open; agree the fixture type with the assembler before layout.

**References.** PCBCart TP (pad diameter, spacing, tall-part clearance, via holes of 0.36 mm or less); Altium, *Circuit Board Design for In-Circuit Testing* (gaps to bodies by their height, via holes; [resources.altium.com](https://resources.altium.com/p/circuit-board-design-circuit-testability)); Altium testpoint rules; Wikipedia, In-circuit testing (bed of nails and flying probe).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."TEST-7"]`, or for one run with `--set TEST-7.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `TEST-7.probe` | `hand` | what the test points are for: a probe held by hand, or the spring needles of a fixture |
| `TEST-7.hand_pad` | 0.5 mm | the narrowest pad a hand probe stays on |
| `TEST-7.hand_gap` | 0.3 mm | the smallest gap between the pads of two test points that the tip of a hand probe does not bridge |
| `TEST-7.fixture_pad` | 0.9 mm | the narrowest pad a fixture needle hits |
| `TEST-7.fixture_spacing` | 2.54 mm | the smallest distance between the centres of two test points with a needle each |
| `TEST-7.tall_part` | 5 mm | a part that stands higher than this off the board is in the way of a fixture's needles |
| `TEST-7.tall_gap` | 2.54 mm | the smallest distance from the centre of a test point to a tall part beside it |
| `TEST-7.body_gap` | 1 mm | the smallest gap between the pad of a test point for a fixture and the body of any part |
| `TEST-7.raised_part` | 2.6 mm | a part that stands higher than this off the board needs `raised_gap` to the test points |
| `TEST-7.raised_gap` | 2 mm | the smallest gap between the pad of a test point for a fixture and the body of a raised part |
| `TEST-7.via_hole` | 0.36 mm | the widest open via hole that the tip of a needle does not enter |
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-7` reports on it.

### `test-7_bodies_and_vias`

<div class="berc-sheet" markdown>
![The test schematic test-7_bodies_and_vias](../../assets/schematics/test-7_bodies_and_vias.svg#only-light){ width="2732" }
![The test schematic test-7_bodies_and_vias](../../assets/schematics/test-7_bodies_and_vias-dark.svg#only-dark){ width="2732" }
</div>

```text
  suggestion TEST-7 #55j    the pad of TP1 is as near as 0.4 mm to the body of R1, less than the 1 a needle needs
                            part R1, part TP1
                            gap to the body = 0.4 mm (pcb test-7_bodies_and_vias.kicad_pcb)
                            probe = fixture (project test-7_bodies_and_vias.berc.toml checks.TEST-7.probe)
                            body_gap = 1 mm (derived TEST-7 default)
                            fix: move the test point away from the part, or to the other side of the board
  suggestion TEST-7 #fxd    TP2 lies under the body or in the courtyard of U1: no needle gets there
                            part TP2, part U1
                            gap to the body = 0 mm (pcb test-7_bodies_and_vias.kicad_pcb)
                            probe = fixture (project test-7_bodies_and_vias.berc.toml checks.TEST-7.probe)
                            body_gap = 1 mm (derived TEST-7 default)
                            fix: move the test point away from the part, or to the other side of the board
  suggestion TEST-7 #ydz    the pad of TP3 has an open via hole of 0.5 mm in it, wider than 0.36: the needle goes into the hole, and a vacuum fixture leaks there
                            part TP3
                            via hole = 0.5 mm (pcb test-7_bodies_and_vias.kicad_pcb)
                            probe = fixture (project test-7_bodies_and_vias.berc.toml checks.TEST-7.probe)
                            via_hole = 0.36 mm (derived TEST-7 default)
                            fix: move the via beside the pad, or have it filled and capped
```

### `test-7_small_and_close_points`

<div class="berc-sheet" markdown>
![The test schematic test-7_small_and_close_points](../../assets/schematics/test-7_small_and_close_points.svg#only-light){ width="946" }
![The test schematic test-7_small_and_close_points](../../assets/schematics/test-7_small_and_close_points-dark.svg#only-dark){ width="946" }
</div>

```text
  suggestion TEST-7 #tpk    TP1 and TP2 are too close together: as little as 0.2 mm between their pads, less than 0.3
                            part TP1, part TP2
                            nearest = 0.2 mm (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            hand_gap = 0.3 mm (derived TEST-7 default)
                            fix: move the test points apart, so that the tip of a probe does not short them
  suggestion TEST-7 #1ga    the pad of TP3 is 0.4 mm wide, less than the 0.5 a hand probe needs
                            part TP3
                            width = 0.4 mm (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            hand_pad = 0.5 mm (derived TEST-7 default)
                            fix: a wider test pad: 1 mm suits hand probes and most fixtures
  suggestion TEST-7 #rgy    no opening in the solder mask over the pad of TP4
                            part TP4
                            mask layers = none on the pads (pcb test-7_small_and_close_points.kicad_pcb)
                            probe = hand (derived TEST-7 default)
                            fix: add the mask layer of its side to the pad
```

### `test-7_tall_parts`

<div class="berc-sheet" markdown>
![The test schematic test-7_tall_parts](../../assets/schematics/test-7_tall_parts.svg#only-light){ width="1148" }
![The test schematic test-7_tall_parts](../../assets/schematics/test-7_tall_parts-dark.svg#only-dark){ width="1148" }
</div>

```text
  suggestion TEST-7 #ab7    too little room for a needle beside J1, 8 mm high: TP1 as near as 1.5 mm from the centre of a pad, less than 2.54 mm, and 1 mm from the edge of a pad, less than 2 mm
                            part J1, part TP1
                            distance to the tall part = 1.5 mm, 1 mm (pcb test-7_tall_parts.kicad_pcb)
                            probe = fixture (project test-7_tall_parts.berc.toml checks.TEST-7.probe)
                            tall_gap = 2.54 mm (derived TEST-7 default)
                            raised_gap = 2 mm (derived TEST-7 default)
                            fix: move the test point away from the tall part, or to the other side of the board
  suggestion TEST-7 #r77    too little room for a needle beside J3, 8 mm high: TP3 as near as 2 mm from the centre of a pad, less than 2.54 mm, and 1.5 mm from the edge of a pad, less than 2 mm
                            part J3, part TP3
                            distance to the tall part = 2 mm, 1.5 mm (pcb test-7_tall_parts.kicad_pcb)
                            probe = fixture (project test-7_tall_parts.berc.toml checks.TEST-7.probe)
                            tall_gap = 2.54 mm (derived TEST-7 default)
                            raised_gap = 2 mm (derived TEST-7 default)
                            fix: move the test point away from the tall part, or to the other side of the board
  suggestion TEST-7 #v4q    too little room for a needle beside J5, 8 mm high: TP6 as near as 1.85 mm from the edge of a pad, less than 2 mm
                            part J5, part TP6
                            distance to the tall part = 1.85 mm (pcb test-7_tall_parts.kicad_pcb)
                            probe = fixture (project test-7_tall_parts.berc.toml checks.TEST-7.probe)
                            raised_gap = 2 mm (derived TEST-7 default)
                            fix: move the test point away from the tall part, or to the other side of the board
```

TEST-7 also fires on the test schematics of other checks: `lay-36_closed_pads`, `test-8_pogo_needles`.

<!-- berc:generated-end -->
