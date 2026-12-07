# `DRAW-12` Symbol placed so its inputs face right and its outputs left (pin types as drawn, after rotation and mirror), against the sheet's left-to-right flow

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| info | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-26 |

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A hint, never a warning. Library orientation is the default. Mirroring, or even an upside-down IC, is fine when it makes the signal flow read better, such as a level shifter whose line side faces the connector it serves. Found from each pin's side after the placement transform and its electrical type: more inputs on the right than the left and more outputs on the left than the right.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
