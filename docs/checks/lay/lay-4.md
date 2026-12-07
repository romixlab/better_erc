# `LAY-4` Check stackup

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The board's layer stack and which nets fill each layer.

**What it catches.** A stackup that gives signals a poor return path: a 4-layer board with a power plane between ground and the bottom signals, or signals routed on a layer whose neighbour is a split power plane. The catalogue recommends signal, ground, ground, signal (SGGS) for 4-layer boards.

**Why it matters.** A signal's return current flows in the plane next to it. If that plane is a power plane, or a plane cut into several rails, the return path detours around the splits and through decoupling capacitors, and the loop radiates and couples. Two ground planes give every signal layer a solid adjacent reference; power is routed as wide traces or pours on the signal layers. It costs nothing at fabrication and saves EMC respins.

**Example.** A 4-layer board stacked signal / ground / 3.3 V / signal, with the 3.3 V plane split into 3.3 V, 1.8 V and 5 V areas: bottom-layer signals that cross the splits have no continuous return. With SGGS the same board has a solid reference under every layer.

**How to check.** Read the stackup and the zones per inner layer from the board file; classify each inner layer by the nets filling it (ground, power, signals, split); compare with the recommended pattern for the layer count and report deviations as suggestions.

**Fix.** For 4 layers, SGGS with power on the outer layers as pours and wide traces; for more layers, every signal layer next to a ground plane.

**References.** Eric Bogatin interviewed by Robert Feranec, *Do You Really Need Power Planes? Are you sure?* (video, linked in the catalogue: [youtu.be/kdCJxdR7L_I](https://youtu.be/kdCJxdR7L_I)); Ott chapter 16; KiCad PCB "Configuring board stackup and physical parameters".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
