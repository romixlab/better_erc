# `SEQ-1` Power sequence that causes faults at power on or off

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-8 |

**Missing:** the order at power-off, the ramp time of each rail.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states.

<!-- berc:facts-end -->

**Looks at.** The supplies of each part with more than one, the converters that make them, and what starts each converter: its enable, its input and the capacitors on the enable.

**What it catches.** A design where the order or timing in which rails come up and go down is not controlled, and some part on the board is sensitive to it: the umbrella entry for start-up and shutdown problems that `SEQ-2`, `SEQ-7`, `SEQ-8` and `SEQ-9` name one by one.

**Why it matters.** Rails ramp at different speeds depending on load, input voltage and temperature. A part powered before its IO rail, an IO bank driven before its supply, a reset released while a rail is still ramping: each works most of the time and fails one power-on in a hundred, the worst kind of field bug.

**Example.** A sensor on an always-on 3.3 V LDO and an MCU on a buck that starts 5 ms later: during those 5 ms the sensor's interrupt output (push-pull, high) drives the unpowered MCU pin and back-powers its rail through the ESD diode (`BKF`), so the MCU sometimes starts from a half-powered state and hangs.

**How to check.** better_erc gives one candidate per board. It lists the pairs of supplies whose converters start by themselves in any order, with the parts that take both. A pair is in order when one supply is made from the other, is enabled by it, or is switched by a pin, and when a capacitor delays an enable. Level translators and isolators are left out, and so are parts whose datasheet allows any order (`any_supply_order` in the part data). Parts whose part data states an order are checked by [`SEQ-7`](seq-7.md). Whether the parts of the list stand any order is for the reviewer to read in their datasheets. Not covered: the order at power-off, and how long each rail takes to ramp.

**Fix.** Make the order explicit: EN from the previous rail's PG, a sequencer or PMIC, tracking (SS/TR) where the datasheet asks for it; scope the ramps at cold and hot.

**References.** SLVA470 §2 (sequential start-up with EN and PG), §3-4 (ratiometric and simultaneous); AM335x §6.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-1` reports on it.

### `seq-1_free_supplies`

<div class="berc-sheet" markdown>
![The test schematic seq-1_free_supplies](../../assets/schematics/seq-1_free_supplies.svg#only-light){ width="1932" }
![The test schematic seq-1_free_supplies](../../assets/schematics/seq-1_free_supplies-dark.svg#only-dark){ width="1932" }
</div>

```text
  warning    SEQ-1 #zhq     U10 and U11 start by themselves, so nothing sets the order of these supplies: +1V2 and +3V3 at U1
                            board seq-1_free_supplies
                            related: net +1V2, net +3V3, part U1, part U10, part U11
                            fix: where a datasheet asks for an order, the enable of the later supply from the power-good output or the rail of the earlier one, or a sequencer
```

SEQ-1 also fires on the test schematics of other checks: `dbg-4_joined_rails`, `seq-7_rise_together`, `short-3_branches`.

<!-- berc:generated-end -->
