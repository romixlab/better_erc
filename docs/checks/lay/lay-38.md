# `LAY-38` Part bodies overlap or hang over a cutout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The courtyards, fab drawings and pads of the fitted parts, the board outline and its cutouts.

**What it catches.** Parts on one side whose courtyards overlap, a part on the leads of a part from the other side, pads over a cutout or past the edge of the board, and bodies that hang over a cutout or the edge.

**Why it matters.** Two bodies in one place cannot both be fitted. A pad over a cutout makes no joint. A body that hangs over an edge has no support there and is in the way of a housing or the next board in the panel.

**Example.** A capacitor sits under the overhang of a USB socket.

**How to check.** Compare the courtyards on each side pair by pair. Where the fab drawing of one part lies on the fab drawing or the pads of the other, the two are in each other's way: an error. Where only the courtyards overlap, the parts may still fit, closer than the footprints ask for: a warning. The body is the box around the lines on the fab layer. A part without a closed courtyard on a side counts there by its pads, such as the leads of a through-hole part on the bottom; the vias in an exposed pad do not count. Two outlines that share less than 0.05 mm only touch. Parts in each other's way on one side are one finding.

Then hold each part against the outline. Soldered pads over a cutout or past the edge are an error. Castellated pads, contact fingers and plated holes cut by the edge belong there. A body that reaches more than `overhang` over an opening, past its outermost pads, is only listed as a candidate: a sensor may look through the hole. The 0.5 mm of `overhang` is a chosen value. A slot between the pads of a part is meant to be there, such as the isolation slot under an optocoupler. Connectors are not held against the outline, and neither is the body of a switch, an LED or a battery. A cutout that a footprint brings itself does not count against its own part.

Parts that are not fitted, mounting holes, test points, net ties and footprints kept out of the BOM are left out. A board file without courtyards, a courtyard that is not closed and an outline that is not closed are named in a note. Parts stacked on purpose, such as a module over low parts, get a waiver.

**Fix.** Move one of the parts, or change the outline.

**References.** IPC-7351B, *Generic Requirements for Surface Mount Design and Land Pattern Standard*, courtyard: the smallest area that keeps a minimum electrical and mechanical clearance around the body and the land pattern; KiCad Library Convention F5.3, courtyard layer requirements.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
