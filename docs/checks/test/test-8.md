# `TEST-8` Fixture needle lands on no pad of the board it presses on (position link)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-13`, layout |

**Data it needs:** layout, project file: links.

<!-- berc:facts-end -->

**Looks at.** A position link of the project file (`[links.NAME]`): the breakout's needle footprints, the board under test's pads on the side that faces them, both from their `.kicad_pcb` files.

**What it catches.** A needle that, with the board placed as the link says, lands on no pad facing it: off every pad, on a pad of the other side, or more than the tolerance away from the nearest one.

**Why it matters.** The fixture never contacts that net. Every test on it fails on good boards, or passes without testing anything when the test only reads a level the needle floats to.

**Example.** A test point moved on the board under test after the breakout was drawn from the old layout; the needle lands 0.8 mm beside the new pad.

**How to check.** Place the board on the breakout: mirror it when it shows the needles the side its own drawing hides, turn it by the link's rotation, move its origin to the link's position. A needle lands on a pad when it lies inside the pad's copper; the finding names the nearest pad within the tolerance.

**Fix.** Move the needle onto its pad, or the pad under the needle. A whole row off by the same distance points at the link's `at`, `rotation` or `side` instead.

**References.** Wikipedia, In-circuit testing (bed of nails); PCBCart TP.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-8` reports on it.

### `test-8_pogo_needles`

<div class="berc-sheet" markdown>
![The test schematic test-8_pogo_needles](../../assets/schematics/test-8_pogo_needles.svg#only-light){ width="789" }
![The test schematic test-8_pogo_needles](../../assets/schematics/test-8_pogo_needles-dark.svg#only-dark){ width="789" }
</div>

```text
  error      TEST-8 #kpv    needle TP6.1 lands at x 120 y 100 of dut, on no pad facing it
                            pin TP6.1
                            position link = links.head (project test-8_pogo_needles.berc.toml links.head)
                            fix: move the needle or the pad; check at, rotation and side of the position link
```

<!-- berc:generated-end -->
