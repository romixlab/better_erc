# `PAS-32` Unshielded inductor near a magnetically sensitive circuit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-23, NET-24, TOOL-3 |

**Missing:** the winding direction, designs without a board file; a board where shielding is the only passive fact known.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology, layout, board pads.

<!-- berc:facts-end -->

**Looks at.** The shielding of the inductors of switching converters, and the distance on the board from each to crystals, magnetic sensors, microphones, audio inputs and shunts that an IC measures across. Also the distance between two unshielded inductors.

**What it catches.** Unshielded (drum, bobbin) or semi-shielded power inductors on boards with circuits a stray magnetic field disturbs: Hall sensors and current sensors, audio and microphone inputs, crystals, reed switches, current-sense loops, other inductors.

**Why it matters.** An open core's field returns through the air around it, couples into nearby loops and radiates. Würth: unshielded inductors are generally the worst offenders for EMI; semi-shielded parts suit boards where nothing nearby is very sensitive. A switching inductor's field also induces audible noise in audio paths and offsets in Hall sensors.

**Example.** A drum-core buck inductor 5 mm from a Hall current sensor: an offset that changes with the converter's load.

**How to check.** The shielding comes from the order code, the description or a drum core footprint; an inductor whose shielding nothing states is not judged. An unshielded one nearer than `unshielded` to a sensitive part is reported, and a semi-shielded one nearer than `semi_shielded`, from pad edge to pad edge. Magnetic sensors (Hall, magnetometer, reed, compass) and microphones are known by the description of the part or its symbol. An audio input is a part whose description says `audio` with `codec`, `ADC`, `preamplifier` or `input`. Next to `power`, `speaker` or `class` (class D), `input` does not count, because a power amplifier has no input of low level. If the project file says `audio = true`, every op-amp counts too. Two unshielded inductors of different converters nearer than `unshielded` to each other are a candidate if the lines through their pads are within 45° of parallel. The direction of the winding needs a look by eye. Without a board file the check does not run.

The defaults of `unshielded` and `semi_shielded` are chosen values: no source states them.

**Fix.** A shielded or moulded inductor, more distance, two neighbours at a right angle, or orientation that keeps the winding start on the switching node.

**References.** WE047; WE118; Altair PollEx, rule Component Direction (two power inductors side by side).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-32"]`, or for one run with `--set PAS-32.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-32.unshielded` | 10 mm | how far an unshielded inductor stays from a sensitive part or another unshielded inductor, from pad edge to pad edge |
| `PAS-32.semi_shielded` | 5 mm | how far a semi-shielded inductor stays from a sensitive part, from pad edge to pad edge |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-32` reports on it.

### `pas-32_inductor_pairs`

<div class="berc-sheet" markdown>
![The test schematic pas-32_inductor_pairs](../../assets/schematics/pas-32_inductor_pairs.svg#only-light){ width="2517" }
![The test schematic pas-32_inductor_pairs](../../assets/schematics/pas-32_inductor_pairs-dark.svg#only-dark){ width="2517" }
</div>

```text
  warning    PAS-32 #8se    the unshielded power inductor L1 is 6 mm from the audio input U9: its stray field reaches them
                            part L1
                            related: part U9
                            shielding = unshielded (sch pas-32_inductor_pairs.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_inductor_pairs.kicad_pcb)
                            distance = at least 10 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, or more distance
                            input in1:9d06699d19121cb4
  warning    PAS-32 #ncc    the unshielded power inductors L1 and L2 of two converters are 4 mm apart with parallel axes: each couples its ripple into the other
                            part L1, part L2
                            related: part U1, part U2
                            L1 shielding = unshielded (sch pas-32_inductor_pairs.kicad_sch)
                            L2 shielding = unshielded (sch pas-32_inductor_pairs.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_inductor_pairs.kicad_pcb)
                            distance = at least 10 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, one of the two turned by 90 degrees, or more distance
```

### `pas-32_stray_fields`

<div class="berc-sheet" markdown>
![The test schematic pas-32_stray_fields](../../assets/schematics/pas-32_stray_fields.svg#only-light){ width="2569" }
![The test schematic pas-32_stray_fields](../../assets/schematics/pas-32_stray_fields-dark.svg#only-dark){ width="2569" }
</div>

```text
  warning    PAS-32 #hfa    the unshielded power inductor L1 is 6 mm from the crystal Y1: its stray field reaches them
                            part L1
                            related: part Y1
                            shielding = unshielded (sch pas-32_stray_fields.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_stray_fields.kicad_pcb)
                            distance = at least 10 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, or more distance
                            input in1:9d06699d19121cb4
  warning    PAS-32 #pq6    the semi-shielded power inductor L2 is 3 mm from the magnetic sensor U5: its stray field reaches them
                            part L2
                            related: part U5
                            shielding = semi-shielded (sch pas-32_stray_fields.kicad_sch)
                            positions = pad edge to pad edge (pcb pas-32_stray_fields.kicad_pcb)
                            distance = at least 5 mm (derived PAS-32 default)
                            fix: a shielded or moulded inductor, or more distance
                            input in1:eb2ff621bb4ce18c
```

<!-- berc:generated-end -->
