# `LAY-36` Pad without a mask opening or paste

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The surface-mount pads of fitted parts, and the mask and paste layers over them.

**What it catches.** A pad with no opening in the solder mask, or without paste of its own or of a paste-only pad over it.

**Why it matters.** A pad under the mask cannot be soldered at all. A pad without paste stays dry in the oven and has to be soldered by hand.

**Example.** A hand-made footprint has its pads on the copper layer only.

**How to check.** For each pad of a fitted part with a pin look for a mask opening and a paste opening on its side that cover part of it. Edge contacts, test points and press-fit pads need no paste.

**Fix.** Add the mask and paste layers of the pad's side to the pads of the footprint.

**References.** IPC-7525, *Stencil Design Guidelines*; IPC-SM-840, *Qualification and Performance Specification of Permanent Solder Mask*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
