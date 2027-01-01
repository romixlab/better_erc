# `LAY-33` Exposed pad without enough thermal vias

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The exposed pads of power packages, and the vias in and beside them.

**What it catches.** An exposed pad of a part that gives off heat with no via, or too few, to a copper plane.

**Why it matters.** Such a package leads most of its heat out through the pad. Without vias the heat stays in a small area of the top copper and the part runs hotter than its datasheet figure by a multiple.

**Example.** A regulator in a QFN-16 turns 1.5 W into heat and has one via under it.

**How to check.** Count the vias whose hole is in the pad, or within `near` of it in copper joined to it, and that meet a pour or a pad on another layer. Plated holes that the footprint brings count too. A via that ends in no copper there counts as none. The vias lead the heat on only as far as the copper that they meet can take it.

For a linear regulator the heat follows from its input and output voltages and the current that the project file states. The estimate of how much warmer the pad gets uses the figures of AN-2020, table 1:

- A hole of the pad has the resistance of its copper wall up to the nearest layer where it meets copper. All holes count side by side, and the copper that they meet on other layers comes after them: it has to give the heat on by the next two ways. With a wall of `plating`, 17.5 µm as in AN-2020, a 0.3 mm hole through 1.65 mm of board has about 261 °C/W.
- Where a plane lies under or over a part of the copper, the heat of that part also crosses the dielectric to it: 435 °C for each watt through a cube of 1 cm. Planes that the vias join are about equally warm and do not cool each other.
- The pad, the pour around it and the copper at the other end of the vias give 1 mW/°C to still air for each cm², on both faces of the board.

More than `rise` at the stated current is a warning when the pad has no via, and a candidate when it has some. The default of 40 °C is the rise that AN-2020 sizes a board for. All of the pour counts as warm as the pad, but solder in the holes and the heat that leaves through the leads are left out, so read the figure as an estimate.

Where the heat is not known, the check lists a pad with fewer vias than usual as a candidate: `vias`, or as many as fit at a pitch of 1 mm. SLMA002H finds five to nine vias adequate for most small dies. A pad with enough vias is a candidate too when the copper that they meet covers less than `far` in all. Its default of 1 cm² is a chosen value: by AN-2020 such a piece gives only 2 mW/°C to the air.

The check says nothing on a pad without a net, or on one that the part data wants open. It leaves out a part when the zones of the pad's net have no current fill, and a note names it.

**Fix.** An array of 0.3 mm vias at a pitch of 1 to 1.2 mm in the pad, joined without thermal relief to planes on the inner layers and the other side.

**References.** TI SLMA002H, *PowerPAD Thermally Enhanced Package* ([ti.com](https://www.ti.com/lit/an/slma002h/slma002h.pdf)), section 2.4. TI SNVA419C, *AN-2020 Thermal Design By Insight, Not Hindsight* ([ti.com](https://www.ti.com/lit/an/snva419c/snva419c.pdf)), table 1 and sections 3.1 and 3.2. TI SLUA271C, *QFN and SON PCB Attachment* ([ti.com](https://www.ti.com/lit/an/slua271c/slua271c.pdf)), section 3.4.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
