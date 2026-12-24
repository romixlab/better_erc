# NAME checks

The `NAME` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

Names are the schematic's documentation and better_erc's input at once: the power structure (`NET-5`) reads rail voltages from net names, polarity checks (`LOGIC-8`) read active-low markers, and reviewers read both.

References used throughout:

- **KiCad Eeschema** · KiCad, *Schematic Editor* 10.0 documentation: "Annotation tool" (numbering per sheet), "Net name assignment rules", "Text markup" (overbar `~{...}`). [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **KiCad Pcbnew** · KiCad, *PCB Editor* 10.0 documentation, "Routing differential pairs" (pair suffixes). [docs.kicad.org/10.0/en/pcbnew/pcbnew.html](https://docs.kicad.org/10.0/en/pcbnew/pcbnew.html)
- **Wikipedia, Logic level** · active-high and active-low, and the usual notations for an active-low name. [en.wikipedia.org/wiki/Logic_level](https://en.wikipedia.org/wiki/Logic_level)
- **Wikipedia, Reference designator** · prefixes and their standards (IEEE 315-1975, ASME Y14.44-2008). [en.wikipedia.org/wiki/Reference_designator](https://en.wikipedia.org/wiki/Reference_designator)
- **SparkFun serial** · SparkFun, *Serial Communication* ("Rules and wiring": TX to RX). [learn.sparkfun.com/tutorials/serial-communication](https://learn.sparkfun.com/tutorials/serial-communication/all)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`NAME-1` Inverted signals named in several notations](name-1.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-2` Differential pairs named in several notations](name-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-3` Fixed-voltage power net without its voltage in the name](name-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-4` UART nets not named by both ends](name-4.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-5` Gap in a designator series](name-5.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-6` Designators not numbered per page](name-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-7` No power net name that strict mode can read](name-7.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-8` Fixed-voltage name on a net that is not fixed](name-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-9` IO numbering out of order against the part's pins](name-9.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-10` Active-low signal without a marker in its name](name-10.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`NAME-11` Negative rail named without its sign](name-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`NAME-12` Unannotated or duplicate reference designator](name-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`NAME-13` Power net name without its source or group](name-13.md) | suggestion | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
