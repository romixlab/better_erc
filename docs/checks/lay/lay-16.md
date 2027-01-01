# `LAY-16` Trace width below the current it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** pours on several layers that share the current, nets with several supplies, IPC-2152.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, layout, board pads, board nets, board copper, board fills, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The nets with a `current` in the project file, the tracks, vias and zone fills that join their pads, and the copper thickness in the board's stackup.

**What it catches.** A track on a power or high-current net whose width (for its copper weight and layer) is below what the net's current needs for the allowed temperature rise. Too few vias, or vias with too small a hole, where the current changes layers. A pour that narrows on the way.

**Why it matters.** Narrow tracks heat up, drop voltage and, at the extreme, fuse. The neck-down where a wide trace meets a small pad or a via is the usual weak spot. The netlist knows nothing about current; the project data has to say how much flows in each net.

**Example.** A 3 A supply goes to the bottom layer through one via with a 0.3 mm hole, which carries about 1.1 A at a rise of 20 °C. A 0.25 mm track on an outer layer of 35 µm (1 oz) copper carrying 2 A to a motor driver: the IPC-2221 formula for external conductors (I = 0.048 · ΔT^0.44 · A^0.725, A in mil²) gives a rise of about 65 °C; a 10 °C rise needs about 0.8 mm. IPC-2152 refines these charts with the board's own heat spreading.

**How to check.** Give the net its current under `[nets]` in the project file. The copper of the net is then followed from the pads of its one supply (a regulator, an inductor, a series part, else a connector) to the pads of everything that may take the current. The net is reported when all ways together carry less than its current.

- Tracks: each piece carries I = k · ΔT^0.44 · A^0.725, with A in mil², k = 0.048 on the outer layers and 0.024 inside, and ΔT from `rise`. The copper thickness comes from the stackup, else from `copper`. Tracks side by side add up. A narrow stretch shorter than `neck` is left to the copper at its ends.
- Vias: a via limits only the current that changes layers in it. Its barrel counts as a conductor inside the board with the area π · t · (d + t), where d is the hole and t the `plating`. With 20 µm, the average that IPC-6012 asks for in class 2, a hole of 0.3 mm carries 0.8 A at a rise of 10 °C. Table 3-1 of TI SLVA959B, from IPC-2152, gives 0.84 A for a hole of 12 mil. A via that is filled through is no limit, as the filling may be copper. The holes of through-hole pads limit nothing.
- Pours: the narrowest place of a filled zone between where the current enters and where it leaves, with all ways side by side in the same copper layer together. It counts when it is longer than `neck` and not within `neck` of those ends. A pour is looked at only when the whole current has to pass it. Pours on two layers that share the current are not judged, nor is a pour so large that the width looked for is below a hundredth of its length.

A branch without a load does not count. A net with several supplies, or with a load that no copper reaches yet, is not judged. The formula is the conservative one: IPC-2152 allows more on a board with planes. The 20 °C of `rise` and the 2 mm of `neck` are chosen values.

**Fix.** Wider tracks or pours, more vias in parallel where the current changes layers, thicker copper.

**References.** IPC-2221B (conductor sizing) and IPC-2152 (current carrying capacity), by title; IPC-6012 (copper in the hole), by title; TI SLVA959B, *Best Practices for Board Layout of Motor Drivers*, section 3.1 ([ti.com](https://www.ti.com/lit/pdf/slva959)); the formula and its constants as printed by Newark, *PCB Trace Width Calculator* ([newark.com/pcb-trace-width](https://www.newark.com/pcb-trace-width)); Altium, *IPC-2221 Calculator for PCB Trace Current and Heating* ([resources.altium.com](https://resources.altium.com/p/ipc-2221-calculator-pcb-trace-current-and-heating)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-16"]`, or for one run with `--set LAY-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-16.rise` | 20 °C | how much warmer than the board a track may get |
| `LAY-16.copper` | 35 µm | the thickness of the copper on layers whose thickness the board file does not state |
| `LAY-16.neck` | 2 mm | a narrow stretch shorter than this is not judged: the wider copper at its ends cools it |
| `LAY-16.plating` | 20 µm | the thickness of the copper in the hole of a via |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-16` reports on it.

### `lay-16_narrow_supply_tracks`

<div class="berc-sheet" markdown>
![The test schematic lay-16_narrow_supply_tracks](../../assets/schematics/lay-16_narrow_supply_tracks.svg#only-light){ width="2560" }
![The test schematic lay-16_narrow_supply_tracks](../../assets/schematics/lay-16_narrow_supply_tracks-dark.svg#only-dark){ width="2560" }
</div>

```text
  warning    LAY-16 #vjf    /+5V_A carries up to 2 A, but between J1 and U1 it runs through a track 0.25 mm wide on F.Cu at x 110 y 100, which carries only 1.19 A when 20 °C warmer than the board (estimate)
                            net /+5V_A
                            related: part J1, part U1
                            track widths = 0.25 mm wide on F.Cu at x 110 y 100 (pcb lay-16_narrow_supply_tracks.kicad_pcb)
                            F.Cu copper thickness = 35 µm (assumed LAY-16.copper)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of the copper = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_A current = 2 A (project lay-16_narrow_supply_tracks.berc.toml nets."/+5V_A".current)
                            fix: a pour, or a track 0.51 mm wide on F.Cu, along the whole way
                            input in1:a43f6eaf27075bed
  warning    LAY-16 #qxj    /+5V_F carries up to 2 A, but between J6 and U6 it runs through tracks 0.15 mm wide on F.Cu at x 110 y 149.6 and 0.15 mm wide on F.Cu at x 110 y 150.4, which together carry only 1.64 A when 20 °C warmer than the board (estimate)
                            net /+5V_F
                            related: part J6, part U6
                            track widths = 0.15 mm wide on F.Cu at x 110 y 149.6 and 0.15 mm wide on F.Cu at x 110 y 150.4 (pcb lay-16_narrow_supply_tracks.kicad_pcb)
                            F.Cu copper thickness = 35 µm (assumed LAY-16.copper)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of the copper = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_F current = 2 A (project lay-16_narrow_supply_tracks.berc.toml nets."/+5V_F".current)
                            fix: a pour, or a track 0.51 mm wide on F.Cu, along the whole way
                            input in1:c7328de7eafd4f81
```

### `lay-16_vias_and_pours`

<div class="berc-sheet" markdown>
![The test schematic lay-16_vias_and_pours](../../assets/schematics/lay-16_vias_and_pours.svg#only-light){ width="3059" }
![The test schematic lay-16_vias_and_pours](../../assets/schematics/lay-16_vias_and_pours-dark.svg#only-dark){ width="3059" }
</div>

```text
  warning    LAY-16 #sz3    /+5V_A carries up to 3 A, but between J1 and U1 it runs through a via with a hole of 0.3 mm at x 108 y 100, which carries only 1.09 A when 20 °C warmer than the board (estimate)
                            net /+5V_A
                            related: part J1, part U1
                            via holes = 0.3 mm at x 108 y 100 (pcb lay-16_vias_and_pours.kicad_pcb)
                            copper in the holes = 20 µm (assumed LAY-16.plating)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of the copper = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_A current = 3 A (project lay-16_vias_and_pours.berc.toml nets."/+5V_A".current)
                            fix: 3 vias with a hole of 0.3 mm side by side where the current changes layers
                            input in1:5a1084693c0164ed
  warning    LAY-16 #39j    /+5V_C carries up to 3 A, but between J3 and U3 its pour on F.Cu narrows to about 0.4 mm at x 107.96 y 119.31, which carries only 1.62 A when 20 °C warmer than the board
                            net /+5V_C
                            related: part J3, part U3
                            pour width = about 0.4 mm at x 107.96 y 119.31 (pcb lay-16_vias_and_pours.kicad_pcb)
                            F.Cu copper thickness = 35 µm (pcb lay-16_vias_and_pours.kicad_pcb)
                            temperature rise = 20 °C (derived LAY-16 default)
                            current of the copper = I = k · ΔT^0.44 · A^0.725 (derived the formula of the IPC-2221 charts)
                            /+5V_C current = 3 A (project lay-16_vias_and_pours.berc.toml nets."/+5V_C".current)
                            fix: make the pour 0.9 mm wide there, or add copper on another layer with vias on both sides of the place
                            input in1:359b3acb30307c2a
```

LAY-16 also fires on the test schematics of other checks: `lay-25_hot_switches`.

<!-- berc:generated-end -->
