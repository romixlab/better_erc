# `DRV-23` Parallel MOSFETs without a gate resistor each

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following. **Folds in:** [`DRV-19`](drv-19.md).

<!-- berc:facts-end -->

**Looks at.** MOSFETs of several packages with the same drain, source and gate net, and what drives that gate net.

**What it catches.** Paralleled MOSFETs whose gates are joined straight, behind one shared resistor or with none, and that something switches with fast edges: a gate driver, a push-pull output of an MCU or a logic part, or a discrete push-pull stage.

**Why it matters.** While both transistors pass through their linear region, the gates, the drains and the wires between them form a resonant loop, and the gain of the transistors keeps it ringing, often above 50 MHz. The shared resistor is not in that loop and damps nothing. The ringing heats the transistors, disturbs the board and can drive a gate past VGS(max) (`DRV-10`).

**Example.** Two paralleled MOSFETs in a 20 A motor switch behind one 10 Ω resistor. At each edge the gates ring against each other, and one of the two fails after some weeks.

**How to check.** From the joined gates the way goes back through resistors and ferrites to the nearest driver. From a shared resistance of `slow_gate` (1 kΩ, a chosen value), or with a capacitor at the gates, the edges are taken as too slow to ring, and nothing is reported. A load switch that one transistor pulls down against a pull-up is not reported either. Nor are gates at a controller whose drive is not known, such as an ideal-diode or hot-swap controller. Two halves of one package count as one transistor. A gate driver output straight on the gates is `DRV-19`'s.

**Fix.** A resistor of a few ohms close to each gate. The shared resistor may stay or go.

**References.** EasyEDA schematic checklist, C-DIS-05 (parallel MOSFETs with a gate resistor each); Toshiba gate drive §4.3 "Gate resistors and switching characteristics"; SLUA618 §2.8 "Effects of Parasitic Components".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-23"]`, or for one run with `--set DRV-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-23.slow_gate` | 1000 Ω | the shared gate resistance from which the MOSFETs switch too slowly to ring against each other |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-23` reports on it.

### `drv-23_parallel_gates`

```text
  suggestion DRV-23 #fzs    Q1 and Q2 are in parallel and U1.5 switches their joined gates behind R1: without a resistor at each gate they can ring against each other at every edge
                            net /GATE1, part Q1, part Q2
                            related: part R1, pin U1.5
                            shared gate resistance = 10 Ω (derived the resistors between the driver and the joined gates)
                            fix: a resistor of a few ohms at each gate, with or without the shared one
                            input in1:f2cb799349e60f7f
  suggestion DRV-23 #w7t    Q3 and Q4 are in parallel and U2.3 switches their joined gates with no gate resistor: without a resistor at each gate they can ring against each other at every edge
                            net /GATE2, part Q3, part Q4
                            related: pin U2.3
                            shared gate resistance = 0 Ω (derived the resistors between the driver and the joined gates)
                            fix: a resistor of a few ohms at each gate, with or without the shared one
                            input in1:65abce73820d9816
  suggestion DRV-23 #50r    Q5 and Q6 are in parallel and Q7 and Q8 switches their joined gates behind R3: without a resistor at each gate they can ring against each other at every edge
                            net /GATE3, part Q5, part Q6
                            related: part Q7, part Q8, part R3
                            shared gate resistance = 4.7 Ω (derived the resistors between the driver and the joined gates)
                            fix: a resistor of a few ohms at each gate, with or without the shared one
                            input in1:5175d9284c93043e
```

DRV-23 also fires on the test schematics of other checks: `rate-5_mosfet_heat`, `rate-5_shared_and_switched`.

<!-- berc:generated-end -->
