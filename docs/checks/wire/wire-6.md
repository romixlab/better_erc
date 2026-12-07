# `WIRE-6` Global label used on one sheet only

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic (label scope, sheet).

**What it catches.** A global label whose name appears on a single sheet and nowhere else in the project.

**Why it matters.** Global labels exist to cross sheets. One that does not is either a local label in the wrong scope (harmless but misleading, and a collision waiting to happen when another sheet reuses the name), or the other end is misspelled and the signal is open (`WIRE-1`, `WIRE-2`).

**Example.** `LED_STATUS` as a global label on the MCU sheet, `LED_STAT` on the front-panel sheet: each is alone, the status LED never lights.

**How to check.** Group global labels by name and sheet; report names that occur on one sheet only, with the closest name elsewhere.

**Fix.** Fix the spelling on the other sheet, or make it a local label if it is meant to stay on one sheet.

**References.** KiCad "Global label only appears once in the schematic" (`single_global_label`, off by default: severity Ignore).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
