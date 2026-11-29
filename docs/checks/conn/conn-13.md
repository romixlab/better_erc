# `CONN-13` Mating pair pinout not mirrored

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | planned | hard, depends on NET-13, VIEW-10 |

<!-- berc:facts-end -->

**Looks at.** Both boards' netlists, the mating connector pair.

**What it catches.** Two boards joined by a board-to-board plug and receptacle, or by an FPC, where pin n on one side does not meet the net the other side expects on pin n: typically because both were drawn as seen from the component side, or because one connector sits on the bottom of its board.

**Why it matters.** Each board's netlist is consistent on its own; the error exists only in the pair. Plug and receptacle footprints mirror each other, and a connector placed on the bottom side mirrors again: a pinout copied from one board to the other without thinking about which way the parts face lands every signal on its neighbour row or its mirror pin. The boards are made, and the first mating shorts supply to ground.

**Example.** A mezzanine on a Hirose DF40-class plug and receptacle, the plug on the bottom of the top board: the designer copied the receptacle's pin table from the base board onto the plug's symbol, so rows A and B are swapped through the mated pair and 3.3 V meets a ground pin.

**How to check.** Join the netlists through the mating pair (`NET-13`) using the connector family's mating map (pin n to pin n for most B2B pairs, with the side each part sits on from the PnP file) and compare net names or net classes per mated pin.

**Fix.** Define the pinout once, as a signal table for the interface, and generate both symbols from it; check the mated pair in a drawing with both parts in their real orientation.

**References.** The connector pair's datasheets (pin 1 position on plug and receptacle); Wikipedia, FFC "Specifications" (type A/D cables for the FPC case, `CONN-14`).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
