# `CONN-13` Mating pair pinout not mirrored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-13, VIEW-10 |

**Data it needs:** graph, rails, multi-board.

<!-- berc:facts-end -->

**Looks at.** Both boards' netlists, the mating connector pair.

**What it catches.** Two boards joined by a board-to-board plug and receptacle, or by an FPC, where pin n on one side does not meet the net the other side expects on pin n: typically because both were drawn as seen from the component side, or because one connector sits on the bottom of its board.

**Why it matters.** Each board's netlist is consistent on its own; the error exists only in the pair. Plug and receptacle footprints mirror each other, and a connector placed on the bottom side mirrors again: a pinout copied from one board to the other without thinking about which way the parts face lands every signal on its neighbour row or its mirror pin. The boards are made, and the first mating shorts supply to ground.

**Example.** A mezzanine on a Hirose DF40-class plug and receptacle, the plug on the bottom of the top board: the designer copied the receptacle's pin table from the base board onto the plug's symbol, so rows A and B are swapped through the mated pair and 3.3 V meets a ground pin.

**How to check.** Join the netlists through the mating pair (`NET-13`) using the connector family's mating map (pin n to pin n for most B2B pairs, with the side each part sits on from the PnP file) and compare net names or net classes per mated pin. better_erc does this for each link between linked boards: it reads each mated pin on its own board and reports a supply that meets ground, a supply of another voltage, or a signal. A connector named with `mate` (`usb-c`, `unkeyed`) is checked in every orientation it fits in. When the pin order reversed, the rows swapped or the columns reversed would have no clash, the finding says so. Signals that meet another signal or ground are [`CONN-21`](conn-21.md). See [Part internals](../../part-internals.md#checks-on-the-link-itself).

**Fix.** Define the pinout once, as a signal table for the interface, and generate both symbols from it; check the mated pair in a drawing with both parts in their real orientation.

**References.** The connector pair's datasheets (pin 1 position on plug and receptacle); Wikipedia, FFC "Specifications" (type A/D cables for the FPC case, `CONN-14`).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-13` reports on it.

### `conn-13_mirrored_mezzanine`

<div class="berc-sheet" markdown>
![The test schematic conn-13_mirrored_mezzanine](../../assets/schematics/conn-13_mirrored_mezzanine.svg#only-light){ width="811" }
![The test schematic conn-13_mirrored_mezzanine](../../assets/schematics/conn-13_mirrored_mezzanine-dark.svg#only-dark){ width="811" }
</div>

```text
  error      CONN-13 #gfa   J1 mates mezz/P1: pin 1 +3V3 meets mezz/GND on pin 1, pin 2 GND meets mezz/+3V3 on pin 2, pin 7 +5V meets mezz/GND on pin 7, pin 8 GND meets mezz/+5V on pin 8; with the rows swapped (pin 1 on pin 2) no pins clash
                            part J1
                            related: part mezz/P1
                            fix: define the pinout once, as a signal table for the interface, and draw both connectors from it, each as it faces the other
  error      CONN-13 #6ry   J2 mates fan/P1: turned round: pin 1 +5V meets fan/GND on pin 3, pin 3 GND meets fan/+5V on pin 1
                            part J2
                            related: part fan/P1
                            fix: define the pinout once, as a signal table for the interface, and draw both connectors from it, each as it faces the other
```

### `conn-13_usb_c_flipped`

<div class="berc-sheet" markdown>
![The test schematic conn-13_usb_c_flipped](../../assets/schematics/conn-13_usb_c_flipped.svg#only-light){ width="811" }
![The test schematic conn-13_usb_c_flipped](../../assets/schematics/conn-13_usb_c_flipped-dark.svg#only-dark){ width="811" }
</div>

```text
  error      CONN-13 #1gv   J1 mates adapter/P1: plug flipped: pin B4 GND meets adapter/VBUS on pin A4
                            part J1
                            related: part adapter/P1
                            fix: define the pinout once, as a signal table for the interface, and draw both connectors from it, each as it faces the other
```

CONN-13 also fires on the test schematics of other checks: `rail-3_linked_boards_at_odds`.

<!-- berc:generated-end -->
