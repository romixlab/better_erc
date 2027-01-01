# `LVL-16` Isolator whose default output is unsafe

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Outputs of digital isolators whose default level is in the [part data](../../part-database.md), and what that level does on their net and behind series resistors.

**What it catches.** An output that goes to the level that switches something on while the input side has no supply: at the input of a gate driver, at the transistor of a relay, motor or solenoid, or at the driver enable of a transceiver.

**Why it matters.** Both sides of an isolator rarely start together. Until the input side has its supply, and again when it fails, the outputs go to a fixed level. Isolators come in two variants for it, high and low. With the wrong one a motor bridge or relay is on while nothing controls it, and an RS-485 node holds the bus.

**Example.** An ISO7720 (default high) between a processor and the UCC27517A of a heater switch. The 12 V side is up first, and the heater is on until the processor side has started. The ISO7720F (default low) keeps it off.

**How to check.** For each output with a default level, look at the parts on its net and behind series resistors. The inputs of a gate driver that turn an output on come from the part data. A transistor counts if the level closes it and it has a relay, motor or solenoid at its output. A transistor that only pulls a signal, a reset and a plain logic input say nothing of what is safe, so they are not judged.

**Fix.** The variant with the other default level. For the ISO77xx family the suffix F is the variant with a default of low.

**References.** TI ISO7720, ISO7721 datasheet SLLSEP3G table 8-2; TI ISO7740, ISO7741, ISO7742 datasheet, device functional modes.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-16` reports on it.

### `lvl-16_default_output`

```text
  warning    LVL-16 #8zs    U6.7 (OUTA) goes high while the input side of U6 has no supply: U7 drives its bus
                            net /DE_ISO, part U6
                            related: part U7, pin U6.7
                            U6.7 default = high (datasheet SLLSEP3G table 8-2 p. 25, input side without supply or input open)
                            fix: the variant of U6 whose default output is low, such as an ISO77xx with the suffix F
  warning    LVL-16 #7q0    U1.7 (OUTA) goes high while the input side of U1 has no supply: the gate driver U3 turns its transistor on
                            net /PWM_ISO1, part U1
                            related: part U3, pin U1.7
                            U1.7 default = high (datasheet SLLSEP3G table 8-2 p. 25, input side without supply or input open)
                            fix: the variant of U1 whose default output is low, such as an ISO77xx with the suffix F
  warning    LVL-16 #e7n    U1.6 (OUTB) goes high while the input side of U1 has no supply: Q1 switches K1 on
                            net /RELAY_ISO1, part U1
                            related: part K1, part Q1, pin U1.6
                            U1.6 default = high (datasheet SLLSEP3G table 8-2 p. 25, input side without supply or input open)
                            fix: the variant of U1 whose default output is low, such as an ISO77xx with the suffix F
```

<!-- berc:generated-end -->
