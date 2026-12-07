# `BOM-22` Maker field without its MPN field

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** MPN and maker fields.

**What it catches.** A fitted part, in the variant checked, with a filled maker field (`Mfg2`) and no filled MPN field beside it (`Mpn2` absent, empty or `~`).

**Why it matters.** The maker names nothing on its own: the MPN it was written for was dropped, or typed into a field with another number, so the part the maker was meant to choose is not the one checked.

**How to check.** Every field whose name starts with `Mfg`, against the MPN fields of the same suffix. better_erc (`erc_checks/src/bom/bom_22.rs`) reports one finding per maker field. Test case `bom-21_mpn_makers` (R6).

**Fix.** Fill in the MPN beside the maker, or drop the maker field when the MPN is gone.

**References.** Catalogue `BOM-21`.

<!-- berc:generated (written by `just book`) -->

BOM-22 also fires on the test schematics of other checks: `bom-21_mpn_makers`.

<!-- berc:generated-end -->
