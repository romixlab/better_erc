# `SHORT-1` Net shorts out a part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** The netlist.

**What it catches.** A two-terminal part (resistor, capacitor, inductor, ferrite, diode), two terminals of a transistor, or both contacts of a switch that sit on the same net, so the part does nothing.

**Why it matters.** Nobody places a resistor to short it out. Both ends on one net nearly always means two labels that collided: a port and a net label with the same name, a label copied with its neighbour's text, or two sheets that both used a generic name like `OUT`. The part is harmless; what the collision joined elsewhere usually is not.

**Example.** A current-sense shunt R12 between `VBAT` and `VBAT_SENSE`, where an ADC divider on another sheet also labelled its top `VBAT`: fine so far. A later edit renames the shunt's load side `VBAT` too, and R12 now has both pads on `VBAT`: the sense amplifier reads zero forever, and the load is joined to the battery through nothing.

**How to check.** For every part, compare the nets of its terminals; two terminals of a passive, or gate-source, drain-source, base-emitter on one net, is a finding (a switch counts with two contacts, or with four that are joined in pairs; FET G-S on one net can be deliberate in a diode-connected stage, which the waiver covers).

**Fix.** Find the label that merged the two nets (`WIRE-2`, `WIRE-12`) and rename it.

**References.** KiCad "More than one name given to this bus or net" (`multiple_net_names`); Altium ERC "Nets with multiple names"; catalogue `WIRE-2`, `WIRE-12`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SHORT-1` reports on it.

### `short-1_shunted_parts`

<div class="berc-sheet" markdown>
![The test schematic short-1_shunted_parts](../../assets/schematics/short-1_shunted_parts.svg#only-light){ width="2715" }
![The test schematic short-1_shunted_parts](../../assets/schematics/short-1_shunted_parts-dark.svg#only-dark){ width="2715" }
</div>

```text
  error      SHORT-1 #ph5   R12 (resistor): both terminals on /VBAT, the part is shorted out
                            net /VBAT, part R12
                            class = resistor (derived class from the library symbol)
                            fix: find the label that merged the two nets (WIRE-2, WIRE-12) and rename it
  error      SHORT-1 #b50   Q2 (MOSFET): D and S on GND, the part is shorted out
                            net GND, part Q2
                            class = MOSFET (derived class from the library symbol)
                            fix: find the label that merged the two nets (WIRE-2, WIRE-12) and rename it
  error      SHORT-1 #ncb   Q1 (MOSFET): G and S on Net-(Q1-G), the part is shorted out
                            net Net-(Q1-G), part Q1
                            class = MOSFET (derived class from the library symbol)
                            fix: find the label that merged the two nets (WIRE-2, WIRE-12) and rename it
```

### `short-1_switch_contacts`

<div class="berc-sheet" markdown>
![The test schematic short-1_switch_contacts](../../assets/schematics/short-1_switch_contacts.svg#only-light){ width="2085" }
![The test schematic short-1_switch_contacts](../../assets/schematics/short-1_switch_contacts-dark.svg#only-dark){ width="2085" }
</div>

```text
  error      SHORT-1 #h8x   SW2 (switch): all contacts on /KEY_2, the part is shorted out
                            net /KEY_2, part SW2
                            class = switch (derived class from the library symbol)
                            fix: find the label that merged the two nets (WIRE-2, WIRE-12) and rename it
  error      SHORT-1 #965   SW1 (switch): all contacts on GND, the part is shorted out
                            net GND, part SW1
                            class = switch (derived class from the library symbol)
                            fix: find the label that merged the two nets (WIRE-2, WIRE-12) and rename it
```

SHORT-1 also fires on the test schematics of other checks: `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `draw-41_pin_lead`, `rail-26_slow_rectifiers`, `short-5_fixture_short`, `wire-5_signal_named_like_rail`.

<!-- berc:generated-end -->
