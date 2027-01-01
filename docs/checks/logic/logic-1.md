# `LOGIC-1` GPIO connections that contradict each other

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-10, RPT-14 |

**Missing:** levels that go through a logic gate, outputs that exclude each other for another reason than a shared rail, a table of every output with more than one load.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Every line that one output of a controller, I/O expander, register or other IC sets, the pins on it that turn something on or off, and the supplies that these outputs switch.

**What it catches.** A GPIO (or an expander or shift-register output) that drives several things at once whose wanted levels conflict: one level enables part A and must disable part B, but the two are needed together; or two outputs meant to be mutually exclusive that one bit can set together.

**Why it matters.** Sharing a pin to save one is common, and the conflict shows up only in a mode that nobody tried on the bench. Since the catalogue's own idea is a per-occurrence table, the check is mostly a review aid: list every GPIO with more than one load and what each level does at each of them.

**Example.** One shift register bit drives both the OE of a low-voltage I2C translator and, through a transistor, the gate of a bus switch: fine, as both must follow each other. Two other bits, one for the 5 V pull-ups and one for the low-voltage path, must never be on together, which only the firmware guarantees. A table makes both cases visible.

**How to check.** better_erc lists two kinds of candidates, and a reviewer who knows the modes of the product decides:

- One output whose high level turns one part on and another one off: an enable and an active-high shutdown, or two transistors that switch supplies the opposite way. Parts that stand in for each other are left out: two supplies of one rail, and two parts that share a signal, such as the buffers of a selector.
- Two outputs that each switch a supply onto the same rail, where current passes from one supply into the other while both are on. Only the firmware keeps the two apart. This kind is judged only on a board where a connector or battery brings a rail in. What the switches do before firmware runs is a matter of [`IO-4`](../io/io-4.md) and [`IO-5`](../io/io-5.md).

Not covered: levels that go through a logic gate, and two outputs that exclude each other for another reason than a shared rail.

**Fix.** Separate pins for functions that must not move together; hardware interlocks (an inverter, a NOR) for combinations that must never happen.

**References.** AoE3 chapter 10.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LOGIC-1` reports on it.

### `logic-1_contradicting_outputs`

<div class="berc-sheet" markdown>
![The test schematic logic-1_contradicting_outputs](../../assets/schematics/logic-1_contradicting_outputs.svg#only-light){ width="2737" }
![The test schematic logic-1_contradicting_outputs](../../assets/schematics/logic-1_contradicting_outputs-dark.svg#only-dark){ width="2737" }
</div>

```text
  error      LOGIC-1 #r22   U1.4 (PA1) and U1.5 (PA2) each switch a supply onto +VIO_A, +3V3 and +1V8: only what sets them keeps two from being on at once, and then one supply drives current into the other
                            net +VIO_A, pin U1.4, pin U1.5
                            related: net +1V8, net +3V3, part Q1, part Q2
                            fix: one output that selects the supply, a gate that lets only one switch on, or switches that block reverse current
  error      LOGIC-1 #jc5   U1.3 (PA0) on /MODE: high turns U3 on and U4 off, low the other way round, so they never work together
                            net /MODE, pin U1.3
                            related: part U3, part U4, pin U3.3, pin U4.3
                            fix: an output for each of them where both are needed at once; nothing where they are alternatives
```

LOGIC-1 also fires on the test schematics of other checks: `io-4_default_states`, `io-5_random_outputs`.

<!-- berc:generated-end -->
