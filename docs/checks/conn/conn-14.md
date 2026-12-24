# `CONN-14` FPC or FFC contact side does not give the pin order

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-13, VIEW-10 |

**Data it needs:** graph, rails, multi-board.

<!-- berc:facts-end -->

**Looks at.** Both ends' connectors (contact side), cable type, board orientation.

**What it catches.** An FPC or FFC link where the contact side of each connector (top or bottom), the cable type and the board orientation do not give the pin order the schematics assume.

**Why it matters.** A type A cable (Molex naming; Würth type 1) has its contacts on the same side at both ends, a type D (type 2) on opposite sides. With two top-contact connectors facing each other on boards that face the same way, a type A cable lands pin 1 on pin N: the order is reversed. Changing the cable type, a connector to bottom-contact, or one board's orientation each flip it again. Get one of the three wrong and every signal is on the wrong pin, often with power onto a signal.

**Example.** A camera board joined to a main board by a 15-pin 1 mm FFC, both connectors top-contact, both boards face up: with a type A cable the camera's 3.3 V on pin 1 lands on the main board's pin 15. Ordering a type D cable instead, or a bottom-contact connector on one side, puts pin 1 on pin 1.

**How to check.** For an FPC/FFC link between two netlists (`NET-13`): the contact side of each connector (part data), the cable type and the side each board is mounted (project, `CFG-2`); derive the pin mapping and compare nets per pin as in `CONN-13`. better_erc takes the cable from `[parts.REF] cable` on the host connector (type and both contact sides) and each connector's board side from the layout or `cable.sides`, derives the pin order and reports the mated pins whose roles clash in it. See [Part internals](../../part-internals.md#flat-cables).

**Fix.** Pick the cable type with the connectors, write it into both schematics and the BOM (the cable has an MPN too), and draw the link once with both ends.

**References.** Wikipedia, FFC "Specifications" (type A / type D, type 1 / type 2); the connector datasheets (contact position).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-14` reports on it.

### `conn-14_ffc_same_side`

<div class="berc-sheet" markdown>
![The test schematic conn-14_ffc_same_side](../../assets/schematics/conn-14_ffc_same_side.svg#only-light){ width="719" }
![The test schematic conn-14_ffc_same_side](../../assets/schematics/conn-14_ffc_same_side-dark.svg#only-dark){ width="719" }
</div>

```text
  error      CONN-14 #rz0   J1 to camera/J1 over a same-side cable, both top-contact on the top (assumed: no layout, no cable.sides): pin 1 meets pin 6: pin 1 +3V3 meets camera/CLK on pin 6, pin 6 /CLK meets camera/+3V3 on pin 1; in the other order no pins clash
                            part J1
                            related: part camera/J1
                            fix: each of these turns the pin order: an opposite-side cable, the other contact side on one connector, one connector on the other side of its board; write the cable into both schematics and the BOM
```

<!-- berc:generated-end -->
