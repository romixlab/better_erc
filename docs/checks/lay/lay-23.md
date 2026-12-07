# `LAY-23` Silk over pads, text too small, bottom text not mirrored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Silk items, pads and mask openings, text sizes and mirroring.

**What it catches.** Silkscreen on pads or vias (clipped by the fab, or printed on solderable copper), text below the fab's minimum height or line width, and bottom-side text that is not mirrored (and so reads backwards).

**Why it matters.** Silk on a pad hinders soldering; the fab clips it, so the reference designator or pin-1 mark the designer counted on disappears. Text below the minimum becomes an illegible smear. Unmirrored bottom text is a sign the item is on the wrong layer or was flipped by hand.

**Example.** Reference designators at 0.6 mm height with 0.1 mm lines, sent to a fab whose minimum is 1.0 mm text and 0.15 mm lines: the assembly house sees blurred blobs and works from the drawing only.

**How to check.** Check silk against pad and mask openings (overlap), text height and stroke width against the fab's limits from the project, and the mirror flag of text on bottom layers.

**Fix.** Keep silk clear of pads (KLC asks for 0.2 mm), text at or above the fab's minimum, bottom text mirrored.

**References.** KLC F5.1 (silkscreen line width 0.10 to 0.15 mm, never over pads, 0.2 mm recommended clearance); JLCPCB capabilities (legend: minimum line width 0.15 mm, minimum text height 1.0 mm, pad to silkscreen 0.15 mm).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
