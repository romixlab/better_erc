# `SHORT-11` Two push-pull outputs on one net

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (NET-7 for pins whose type the symbol gets wrong |

**Data it needs:** graph, part classes, fitted parts.

<!-- berc:facts-end -->

**Looks at.** Pin types (output vs open-drain, tri-state).

**What it catches.** A net with two or more pins that are push-pull outputs, with no series resistor between them.

**Why it matters.** When they disagree, one pulls high and the other low: tens of milliamps flow from rail to ground through both output stages, the net sits at an undefined voltage, and both drivers heat or degrade. Tri-state and open-drain outputs are made to share a net; push-pull ones are not.

**Example.** An Ethernet PHY's 50 MHz `REF_CLK` drawn with both a crystal oscillator and the MCU's MCO pin on it, one of the two meant as an assembly option and neither marked DNP: two clocks of slightly different frequency beat against each other, the net spends part of every cycle in contention, and the PHY loses link at random.

**How to check.** Pin types per net from the netlist; outputs of type "output" (not tri-state, not open collector) counted per net, with series resistors breaking the count (`NET-10`).

Outputs that take turns are left out: each part has an output enable that a signal switches, or a chip select when the output is the data line of an SPI target, and no two parts are turned on by the same level of the same net. Two ADCs on one `MISO` with a chip select each are such a pair. The data output of a display driver, LED driver or shift register feeds the next part of a chain and drives with the chip select inactive (`DOUT` of a MAX7221), so it does not count. An enable tied active, or one chip select for both parts, is still a finding.

**Fix.** Make one of them open-drain or tri-state, combine through a gate, or separate them with a series resistor so a conflict is limited.

**References.** SDYA009 §7 "Bus Contention" (Figure 26, Table 4); KiCad "ERC violation severity and pin conflicts map" (output to output is an error by default); MAX7219/MAX7221 datasheet, pin description of `DOUT`; Wikipedia, Bus contention; Wikipedia, Open collector "Wired logic".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-11` reports on it.

### `short-11_no_rails`

<div class="berc-sheet" markdown>
![The test schematic short-11_no_rails](../../assets/schematics/short-11_no_rails.svg#only-light){ width="880" }
![The test schematic short-11_no_rails](../../assets/schematics/short-11_no_rails-dark.svg#only-dark){ width="880" }
</div>

```text
  error      SHORT-11 #wpe  /BUS: push-pull outputs U1.2 (Y), U2.2 (Y) drive one net
                            net /BUS, part U1, part U2, pin U1.2, pin U2.2
                            fix: make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP
```

### `short-11_output_conflict`

<div class="berc-sheet" markdown>
![The test schematic short-11_output_conflict](../../assets/schematics/short-11_output_conflict.svg#only-light){ width="1187" }
![The test schematic short-11_output_conflict](../../assets/schematics/short-11_output_conflict-dark.svg#only-dark){ width="1187" }
</div>

```text
  error      SHORT-11 #tg7  /REF_CLK: push-pull outputs U1.1 (MCO1), X1.3 (OUT) drive one net
                            net /REF_CLK, part U1, part X1, pin U1.1, pin X1.3
                            fix: make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP
```

### `short-11_released_outputs`

<div class="berc-sheet" markdown>
![The test schematic short-11_released_outputs](../../assets/schematics/short-11_released_outputs.svg#only-light){ width="2566" }
![The test schematic short-11_released_outputs](../../assets/schematics/short-11_released_outputs-dark.svg#only-dark){ width="2566" }
</div>

```text
  error      SHORT-11 #2de  /BUS_Z: push-pull outputs U6.4 (Y), U9.4 (Y) drive one net
                            net /BUS_Z, part U6, part U9, pin U6.4, pin U9.4
                            fix: make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP
  error      SHORT-11 #w8d  /MISO_2: push-pull outputs U4.4 (MISO), U5.4 (MISO) drive one net
                            net /MISO_2, part U4, part U5, pin U4.4, pin U5.4
                            fix: make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP
  error      SHORT-11 #app  /MISO_3: push-pull outputs U10.4 (MISO), U11.4 (DOUT) drive one net
                            net /MISO_3, part U10, part U11, pin U10.4, pin U11.4
                            fix: make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP
```

SHORT-11 also fires on the test schematics of other checks: `bom-4_two_groups`, `conn-15_debug_pinouts`, `eth-6_ref_clk_direction`, `hs-4_pair_partners`, `io-4_shared_enable`, `name-4_uart_names`, `rail-1_unpowered_pins`.

<!-- berc:generated-end -->
