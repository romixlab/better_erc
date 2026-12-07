# `WIRE-17` ERC or DRC rules silenced in the project file

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The project file.

**What it catches.** ERC or DRC rules whose severity the project lowered to "ignore" (or warning), and ERC exclusions, listed in the report.

**Why it matters.** Silencing a rule is sometimes right (a library that has no power-flag habit), but it applies to the whole project and to every later edit: a rule ignored once for one false positive hides every true positive after it. A review should know which nets were never checked.

**Example.** `pin_not_connected` set to ignore in `.kicad_pro` to quiet a connector with many unused pins: the next revision adds an MCU whose VDDA is left open, and KiCad says nothing.

**How to check.** Read the rule severities and exclusions from the project file (`berc textconv` already prints them per section) and report the ones that differ from KiCad's defaults.

**Fix.** Restore the default severity and waive the individual case with an exclusion that names the item.

**References.** KiCad section "ERC violation severity and pin conflicts map"; KiCad source `eeschema/erc/erc_settings.cpp` (the `erc` object of `.kicad_pro`: `rule_severities`, `erc_exclusions`, `pin_map`); Altium ERC "Suppressing ERC Violations".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
