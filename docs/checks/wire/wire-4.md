# `WIRE-4` Hierarchical sheet pin without a matching label

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** The schematic (sheet pins and hierarchical labels).

**What it catches.** A sheet pin on a hierarchical sheet symbol with no hierarchical label of the same name inside the sheet, a hierarchical label inside with no sheet pin outside, or a sheet pin with no wire on the parent.

**Why it matters.** The sheet pin is the only path from the parent into the child sheet. If either side is missing or unwired, the signal stops at the sheet border while both sheets look complete when read alone. It typically happens after renaming a label inside the sheet without updating the sheet symbol.

**Example.** A motor driver sheet used twice (`MOTOR_L`, `MOTOR_R`) whose inner label was renamed from `FAULT` to `nFAULT`: both sheet symbols still show `FAULT`, the MCU never sees either driver's fault output.

**How to check.** Match sheet pins against hierarchical labels per sheet by exact name; check each sheet pin has a wire or label on the parent.

**Fix.** Re-import the sheet pins from the child (KiCad: "Import Sheet Pin") and wire them; delete stale ones.

**References.** KiCad "Mismatch between hierarchical labels and sheet pins" (`hier_label_mismatch`), sections "Hierarchical sheet pins" and "Syncing sheet pins"; Altium ERC "Port not linked to parent sheet symbol", "Sheet Entry not linked to child sheet".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
