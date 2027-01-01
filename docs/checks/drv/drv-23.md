# `DRV-23` Parallel MOSFETs without a gate resistor each

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** MOSFETs of several packages with the same drain, source and gate net, and what drives that gate net.

**What it catches.** Paralleled MOSFETs whose gates are joined straight, behind one shared resistor or with none, and that something switches with fast edges: a gate driver, a push-pull output of an MCU or a logic part, or a discrete push-pull stage.

**Why it matters.** While both transistors pass through their linear region, the gates, the drains and the wires between them form a resonant loop, and the gain of the transistors keeps it ringing, often above 50 MHz. The shared resistor is not in that loop and damps nothing. The ringing heats the transistors, disturbs the board and can drive a gate past VGS(max) (`DRV-10`).

**Example.** Two paralleled MOSFETs in a 20 A motor switch behind one 10 Ω resistor. At each edge the gates ring against each other, and one of the two fails after some weeks.

**How to check.** From the joined gates the way goes back through resistors and ferrites to the nearest driver. From a shared resistance of `slow_gate` (1 kΩ, a chosen value), or with a capacitor at the gates, the edges are taken as too slow to ring, and nothing is reported. A load switch that one transistor pulls down against a pull-up is not reported either. Nor are gates at a controller whose drive is not known, such as an ideal-diode or hot-swap controller. Two halves of one package count as one transistor. A gate driver output straight on the gates is `DRV-19`'s.

**Fix.** A resistor of a few ohms close to each gate. The shared resistor may stay or go.

**References.** EasyEDA schematic checklist, C-DIS-05 (parallel MOSFETs with a gate resistor each); Toshiba gate drive §4.3 "Gate resistors and switching characteristics"; SLUA618 §2.8 "Effects of Parasitic Components".

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
