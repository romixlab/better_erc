# `LAY-36` Pad without a mask opening or paste

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The surface-mount pads and edge contacts of fitted parts whose pin connects to another pin, and the solder mask and paste layers over them.

**What it catches.** A pad with no opening in the solder mask, or a pad for the oven with no paste of its own, of a paste-only pad or of a drawn shape over it.

**Why it matters.** A pad under the mask cannot be soldered at all. A pad without paste stays dry in the oven and has to be soldered by hand.

**Example.** A hand-made footprint has its pads on the copper layer only.

**How to check.** For each pad look for an opening in the mask and one in the paste on its side: the layers of the pad itself, a pad on that layer alone, or a shape or zone drawn on it. An opening that only touches the pad counts. A negative margin of the pad, its footprint or the board can close the opening the pad makes itself. A pad of several pieces that touch is open when one of them is.

A missing mask opening is an error, and missing paste is a warning. A pad that lacks both is reported for the mask only. Parts of one library footprint are one finding. Edge contacts, test pads and castellated edges need no paste, nor does a part that is left out of the placement files or soldered through its holes, as long as none of its pads has any. A connector, a switch, a battery or a part of unknown kind may be pressed on, screwed on or soldered by hand, and a holder may have soldered clips beside a bare contact for its coin cell. Missing paste there is only a candidate. So is a pad without paste when another pad of the same number has some, as in a footprint that takes one of two packages.

Left out are parts that are drawn in copper on purpose (printed antennas, net ties, solder jumpers, parts left out of the bill of materials), pads that connect nothing, and test points, whose mask `TEST-7` checks. Where the file does not state the attributes of the footprints, a part without any mask opening is a candidate. Where it does not state the paste, a note says that only the mask was looked at.

**Fix.** Add the mask and paste layers of the pad's side to the pads of the footprint. Where a margin closes the opening, correct the margin.

**References.** IPC-7525, *Stencil Design Guidelines*; IPC-SM-840, *Qualification and Performance Specification of Permanent Solder Mask*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
