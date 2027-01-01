# `PIN-19` Joined pins of one part on different nets

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** Pins of one part that have the same name and carry one current: the outputs of a regulator, a load switch or another converter, the supply inputs of such a part with one output, and the drain and source pins of a single MOSFET.

**What it catches.** Such pins on different nets. In the list of candidates: some of the pins on the net and others open.

**What it leaves out.** Pins whose nets a resistor up to 100 Ω, a ferrite bead, an inductor, a fuse, a jumper or a net tie joins, such as two outputs with a ballast resistor each. A part with several channels whose pins share their names: a signal pin such as `EN` comes twice, or the pins are in different units of the symbol. Connectors. The core supply outputs of a controller and of any other part that is no converter: each such pin may have a capacitor of its own. ST allows that for the `VCAP` pins of an STM32. Joined pins with different names, such as `SW` and `SWA`: the part data states those as a tie, which the checks on required connections read.

**Why it matters.** The part joins the pins inside, so the two nets are shorted through its package, and one pin may carry the current that two were meant for. In the layout the second net is a separate one, and nothing says that its copper is missing.

**Example.** A load switch with its output on pins 5 and 6. The net was renamed at pin 5 only, so the loads hang on `VOUT` and pin 6 sits alone on `VOUT_1`.

**How to check.** For each power part, compare the nets of all pins with the same name.

**Fix.** All pins of the terminal on one net. A pin that the datasheet allows open gets a waiver with the section that says so.

**References.** TI TPS22965 datasheet, SLVSBJ0 (two pins each for VIN and VOUT). ST DS12110, section 7.3.2 (an external capacitor at the VCAP pins, two in all).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-19` reports on it.

### `pin-19_joined_pins`

<div class="berc-sheet" markdown>
![The test schematic pin-19_joined_pins](../../assets/schematics/pin-19_joined_pins.svg#only-light){ width="2633" }
![The test schematic pin-19_joined_pins](../../assets/schematics/pin-19_joined_pins-dark.svg#only-dark){ width="2633" }
</div>

```text
  warning    PIN-19 #ay8    the S pins of Q1 are one terminal, and they are on different nets: Q1.1 (S), Q1.2 (S) and Q1.3 (S) on /SRC_1 and GND
                            net /SRC_1, net GND, part Q1
                            related: pin Q1.1, pin Q1.2, pin Q1.3
                            fix: all pins of the terminal on one net; a net label that was renamed at one pin only is the usual cause
  warning    PIN-19 #9v1    the VOUT pins of U1 are one terminal, and they are on different nets: U1.5 (VOUT) and U1.6 (VOUT) on /VOUT_A and /VOUT_A_1
                            net /VOUT_A, net /VOUT_A_1, part U1
                            related: pin U1.5, pin U1.6
                            fix: all pins of the terminal on one net; a net label that was renamed at one pin only is the usual cause
  warning    PIN-19 #90k    U2.6 (VOUT) of U2 left open, while U2.5 (VOUT) on +3V3_B: the pins share the current of one terminal
                            net +3V3_B, part U2
                            related: pin U2.5, pin U2.6
                            fix: every pin of the terminal on the net, unless the datasheet allows some of them open
```

<!-- berc:generated-end -->
