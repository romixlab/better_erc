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

**How to check.** Count the vias whose barrel is in the pad or in the copper joined to it close by, and that reach a plane or a pour. None under a part with a known loss is a finding by itself. Otherwise compare with the count the datasheet or the loss asks for.

**Fix.** An array of 0.3 mm vias at a pitch of about 1.2 mm in the pad, to planes on the inner layers and the other side.

**References.** TI SLMA002H, *PowerPAD Thermally Enhanced Package* ([ti.com](https://www.ti.com/lit/an/slma002h/slma002h.pdf)).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
