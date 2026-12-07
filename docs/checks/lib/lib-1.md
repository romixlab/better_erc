# `LIB-1` Pin names differ from the same part elsewhere

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** A part database keyed by MPN, pin names per symbol.

**What it catches.** One part (same MPN or same library part) whose symbol names its pins differently from another symbol of the same part in the database: `PG` in one project, `PGOOD` in the next, `PA13` here and `SWDIO` there.

**Why it matters.** Most checks find pins by name or role: the pull-up check looks for `SDA`, the reset checks for `NRST`, the regulator checks for `EN` and `FB`. A symbol with its own private names silently drops out of those checks, and a reviewer who knows the part from another board reads the wrong function into a pin. Two symbols for one part also mean two places where a pinout error can hide, and they drift apart with every fix applied to only one.

**Example.** A TPS62130 drawn once from the KiCad library (pins `PG`, `FB`, `SS/TR`) and once by hand for an older project (`PGOOD`, `VFB`, `SS`). The power-good pull-up check works on the first board and reports nothing on the second, although both have the same missing pull-up.

**How to check.** Group the symbols of the netlist by MPN (or library part) against the database; compare pin number to name per group and report the pins whose names differ. Normalise case and common separators first (`PA13/SWDIO` vs `PA13`) so only real differences remain.

**Fix.** One symbol per part in the library, the vendor's pin names, alternate functions in the pin name or as KiCad alternate pin functions; replace the private copies.

**References.** KLC S4.1 (general pin requirements), S4.2 (pins grouped by function); KiCad ERC "Symbol doesn't match copy in library".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
