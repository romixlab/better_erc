# `LIB-32` Variant's symbol has other pins than the base symbol

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on IMP-13 |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** The schematic's variants that draw a part with another library symbol, or with another pin map (KiCad after version 10).

**What it catches.** A variant whose part has a function on another pad than the base part: IN and EN exchanged, a supply on a pad that is open on the board, a pad that gets no net. And a wired pad that the variant's symbol has no pin for.

**Why it matters.** The board is made once, with the nets of the base symbol. The variant only changes what is placed on it, so its part meets the wrong nets while the base design is clean. When the two symbols do not match, KiCad draws the base symbol in the variant without a message.

**Example.** A low-cost variant replaces an LDO in SOT-23-5 by one with IN and EN exchanged. The base build works. In the variant the input current comes from the enable net, and the output stays low.

**How to check.** For each part that a variant fits with a symbol or pin map of its own, the pin names at each pad are compared with those of the base symbol. Case, separators, active-low marks and the many names of ground do not count. A pad is reported when the two names have no function in common and one symbol has that function at another pad on another net. IN and EN exchanged are no finding where the board ties them together. Names that the other symbol has nowhere (`VIN` for `IN`, `SHDN` for `EN`) are not reported. A pad that is open in the variant's part is fine, since the net on it does no harm.

- It is an error when a function is at another pad, or when the variant's part has a pin without a net. It is a warning when the variant's symbol only lacks a pin that is wired.
- All variants are looked at, or with `--variant` that one. A variant that does not fit the part, or gives it another footprint, is left out.
- A symbol that is not in the schematic file is a note of the import.
- A variant that only changes the value or the part number keeps the base symbol. [`LIB-1`](lib-1.md) compares that symbol with the part data of the variant's part number when `--variant` names the variant.

KiCad's ERC rule `variant_symbol_incompatible` is stricter: it also wants the same pin positions, types and units. [`WIRE-19`](../wire/wire-19.md) brings it in.

**Fix.** Fit a part with the pinout of the base part. When there is none, give each part a place of its own on the board, and fit one of them per variant.

**References.** KiCad schematic editor, electrical rules `variant_symbol_incompatible` and `variant_symbol_invalid` ([source of the rules](https://gitlab.com/kicad/code/kicad/-/blob/master/eeschema/erc/erc.cpp)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-32` reports on it.

### `lib-32_variant_pins`

```text
  error      LIB-32 #1nd    In variant `Low cost` U1 has the symbol Fixture:LDO_EN1, whose pins are not those of Fixture:LDO: U1.1 (IN) is EN and U1.3 (EN) is IN
                            part U1, pin U1.1, pin U1.3
                            variant symbol = Fixture:LDO_EN1 (sch lib-32_variant_pins.kicad_sch)
                            fix: fit a part with the pinout of the base part, or give each part a place of its own on the board and fit one of them per variant
  warning    LIB-32 #387    In variant `Low cost` U4 has the symbol Fixture:LDO_NO_EN, whose pins are not those of Fixture:LDO: it has no pin for U4.3 (EN)
                            part U4, pin U4.3
                            variant symbol = Fixture:LDO_NO_EN (sch lib-32_variant_pins.kicad_sch)
                            fix: fit a part with the pinout of the base part, or give each part a place of its own on the board and fit one of them per variant
```

<!-- berc:generated-end -->
