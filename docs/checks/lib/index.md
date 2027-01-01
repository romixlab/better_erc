# LIB checks

The `LIB` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **KLC** · KiCad Library Conventions, the rule set of the official KiCad libraries; rule numbers below (F4.4, S4.4, ...) are its own. Read from the source repository (klc.kicad.org sits behind a bot check). [gitlab.com/kicad/libraries/klc](https://gitlab.com/kicad/libraries/klc)
- **KiCad ERC** · KiCad 9 Schematic Editor manual, "List of ERC checks". [docs.kicad.org/9.0/en/eeschema](https://docs.kicad.org/9.0/en/eeschema/eeschema.html#list-of-erc-checks)
- **KiCad PCB** · KiCad 9 PCB Editor manual. [docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html)
- **IPC-7351B** · IPC, *Generic Requirements for Surface Mount Design and Land Pattern Standard*: land pattern sizes from the terminal dimensions and tolerances, courtyard excess.
- **SLUA271** · TI, *QFN and SON PCB Attachment*, Rev. C (2023). [ti.com/lit/an/slua271](https://www.ti.com/lit/an/slua271/slua271.pdf)
- **SLMA002** · TI, *PowerPAD Thermally Enhanced Package*, Rev. H (2018). [ti.com/lit/an/slma002](https://www.ti.com/lit/an/slma002/slma002.pdf)
- **Wikipedia, Footprint** · a short overview of footprints and land patterns. [en.wikipedia.org/wiki/Footprint_(electronics)](https://en.wikipedia.org/wiki/Footprint_%28electronics%29)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`LIB-1` Symbol pin names differ from the same part elsewhere](lib-1.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-2` Connector pinout differs from its standard](lib-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-3` MOSFET symbol pins not named G/D/S](lib-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-4` Wrong pin electrical type](lib-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-5` Symbol pins missing or duplicated against the package](lib-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-6` Footprint does not match the MPN's package](lib-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LIB-7` Symbol pin name hides a shared special function](lib-7.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-8` Footprint pads too small or too large for the terminals](lib-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-9` Footprint without a pin-1 or polarity mark](lib-9.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-10` Exposed pad not connected, or connected when it must float](lib-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LIB-11` Symbol pins mapped to wrong pads on a polarized part](lib-11.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-12` Footprint without a courtyard](lib-12.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LIB-13` Units of one symbol disagree on footprint, value or power](lib-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-14` Unit of a multi-unit part not placed](lib-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-15` Symbol without power pins](lib-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-16` Symbol pin without a pad, or pad without a pin](lib-16.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`LIB-17` Symbol or footprint link out of date](lib-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-18` Footprint mirrored from a bottom view](lib-18.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-19` Hidden pin not grouped with a pin of the same meaning](lib-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-20` Placed footprint overrides the symbol's own `Footprint`](lib-20.md) | info | <span class="berc-dot berc-done">●</span> done |
| [`LIB-21` Library outside the project's allowed set](lib-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-22` 3D model file missing or unreadable](lib-22.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-23` 3D model reaches out of the courtyard](lib-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-24` Copper pad without a lead of the 3D model on it](lib-24.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-25` 3D model scaled](lib-25.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-26` 3D model file not in millimetres](lib-26.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`LIB-27` 3D model turned by an odd angle](lib-27.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-28` Footprint with no 3D model shown](lib-28.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`LIB-29` Placed symbol carrying a `ki_` field](lib-29.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-30` Dropped: `mx3:` Datasheet link check](lib-30.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`LIB-31` Footprint attribute disagrees with its pads](lib-31.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`LIB-32` Variant's symbol has other pins than the base symbol](lib-32.md) | error | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
