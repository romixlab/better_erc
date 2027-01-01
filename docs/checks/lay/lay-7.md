# `LAY-7` Test point without its net name on the silk

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout, board pads, board nets, board silk, board texts.

<!-- berc:facts-end -->

**Looks at.** Test points on the board and the net each is on, the silk texts of their footprints and the board's silk texts near their pads.

**What it catches.** A test point whose net name (or a short label for it) is not printed next to it.

**Why it matters.** At bring-up and repair, a test point labelled `TP12` sends everyone to the schematic for every probe. With `SWCLK`, `3V3` or `VBUS` printed beside it, measurements go faster and fewer probes land on the wrong point (a 20 V rail next to a 1.8 V one is how parts get killed).

**Example.** The SWD test points of an MCU board carry no names, so the person with the probe has to look up which one is `SWCLK`. Silk text beside each point fixes it.

**How to check.** For each test point placed on the board, look for a silk text on a side its copper is on that names the net: any shown text of its footprint, or a board text within `reach` of its pad. The net name counts without its sheet path, wherever it stands in the text; so does a short label, which is how the name starts or ends or one of its words (`TX` for `UART_TX`), a voltage written either way (`3.3V` for `+3V3`) and KiCad's text variable `${NET_NAME(1)}`. The test point's designator is no short label. Test points on nets nobody named (`Net-(R1-Pad1)`) are left out: there is no name to print. A board text that is the whole name of another, nearer test point's net is the label of that one. The 5 mm of `reach` is a chosen value. One finding lists all such test points of the board with their nets. On an IPC-2581 or ODB++ file the check runs when the file has the words of its texts, as those of KiCad do. An ODB++ job does not say which footprint a text belongs to, so there only `reach` counts.

**Fix.** Show the net name as silk text next to each test point (a text variable such as `${NET_NAME(1)}` in the footprint keeps it in sync).

**References.** KiCad PCB "Editing footprint fields".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-7"]`, or for one run with `--set LAY-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-7.reach` | 5 mm | how far from a test point's pad a board text may stand and still be its label |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-7` reports on it.

### `lay-7_test_point_names`

<div class="berc-sheet" markdown>
![The test schematic lay-7_test_point_names](../../assets/schematics/lay-7_test_point_names.svg#only-light){ width="938" }
![The test schematic lay-7_test_point_names](../../assets/schematics/lay-7_test_point_names-dark.svg#only-dark){ width="938" }
</div>

```text
  suggestion LAY-7 #p84     4 test points have no silk text at them that names their net: TP1 (SWCLK), TP4 (VBUS), TP7 (BOOT0) and TP10 (MOTOR_CTRL)
                            part TP1, part TP4, part TP7, part TP10
                            related: net /BOOT0, net /MOTOR_CTRL, net /SWCLK, net /VBUS
                            fix: print the net name beside the test point; the text variable ${NET_NAME(1)} on the footprint's silk keeps it in step with the schematic
```

LAY-7 also fires on the test schematics of other checks: `lay-28_pair_lengths`, `lay-2_areas`, `lay-36_closed_pads`, `lay-45_stubs`, `test-7_bodies_and_vias`, `test-7_small_and_close_points`, `test-7_tall_parts`, `test-8_pogo_needles`.

<!-- berc:generated-end -->
