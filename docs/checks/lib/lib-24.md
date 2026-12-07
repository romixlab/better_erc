# `LIB-24` Copper pad with no lead of the 3D model over it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-12 |

<!-- berc:facts-end -->

**Looks at.** The footprint's pads and its model.

**What it catches.** A copper pad on the front (SMD or plated, not a package via) that no part of the model's bottom slice lies over: the model's lowest 0.2 mm, seen from below, against each pad's copper.

**Why it matters.** The model is the third source of truth beside the datasheet drawing and the footprint. A pad without a lead over it means the model is offset, turned, mirrored or for another package, or the footprint's pads are where the part has none. Either way one of the three is wrong.

**Example.** A SOT-23 model turned by 90° on its footprint: its three leads stand between the pads.

**How to check.** Each triangle of the placed mesh clipped to the slice, projected down and counted on a grid (at most 2000 cells a side, 5 µm cells for a small package) against each pad's copper outline; a pad with no cell under a lead is the finding. better_erc: `berc fp model`, `Leads` and `PadLeads`. A body that rests on the board counts as a lead: the per-pad share (`--details`) tells it apart.

**Fix.** Correct the model's rotation and offset, or the footprint's pads against the datasheet.

**References.** None beyond the package drawing; `TOOL-12`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
