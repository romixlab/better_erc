# `CLK-6` Reset button without a capacitor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, RPT-13 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Switch parts on reset nets.

**What it catches.** A reset button with no capacitor on the reset net.

**Why it matters.** A bouncing reset button gives a train of short resets; parts with a minimum reset pulse width (the USB251xB needs RESET_N low for at least 1 µs after its supplies are valid) may see a pulse too short to be a clean reset, and ESD from a finger lands directly on the pin.

**Example.** A reset button straight to `NRST` on a board with a 1 m cable to the button panel: every press gives a burst of resets and occasionally a half-reset peripheral.

**How to check.** Switches on reset nets (`IMP-1`) with no capacitor to ground on that net. A button behind a series resistor is right with the capacitor on its own side too. Report "hw debounce: yes/no" for the reset input in the programmer report (`RPT-13`). Some makers forbid a capacitor straight on the pin, and the part data says so with [`reset_capacitor`](../../part-database.md): on a PIC32 one behind a series resistor counts, and on a processor that needs a fast edge the fix is a debounce circuit instead.

**Fix.** 100 nF to ground on the reset net (with the pull-up, a ms-range time constant).

**References.** USB251xB §5.5.1 [ww1.microchip.com/…/00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf); AN5096 §6.1.2; DS70005439B §9; SPRAD21 §6.1.4.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-6` reports on it.

### `clk-6_reset_buttons`

<div class="berc-sheet" markdown>
![The test schematic clk-6_reset_buttons](../../assets/schematics/clk-6_reset_buttons.svg#only-light){ width="2966" }
![The test schematic clk-6_reset_buttons](../../assets/schematics/clk-6_reset_buttons-dark.svg#only-dark){ width="2966" }
</div>

```text
  suggestion CLK-6 #m9d     U3.3 (RESET) on /PHY_RESET: reset button SW3 with no capacitor; each bounce is a reset (hw debounce: none)
                            net /PHY_RESET, pin U3.3
                            related: part SW3
                            fix: 100 nF to ground on the reset net (with the pull-up, a time constant in the ms range)
```

CLK-6 also fires on the test schematics of other checks: `boot-13_processor_only_reset`, `clk-7_reset_capacitor_rules`.

<!-- berc:generated-end -->
