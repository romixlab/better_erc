# `WIRE-14` Ground-named pin on a net that is not a ground

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, rails.

<!-- berc:facts-end -->

**Looks at.** Pin names, the power structure.

**What it catches.** A pin named GND, VSS, AGND, DGND, PGND or similar whose net is not one of the project's grounds.

**Why it matters.** Ground pins wired to a signal or a rail are nearly always a symbol whose pin numbers do not match the part, a label typo, or a ground net with a non-ground name (`RETURN` not recognised). When the part has a real negative supply on that pin, the check is a reminder to confirm it, then waive.

**Example.** A boost converter symbol drawn for the SOT-23-6 variant used on the SOT-563 footprint: the "GND" pin lands on the SW net in the netlist and the part shorts its own switch node at power-up. The legitimate case: an LM358 run from ±12 V, whose pin 4 is named GND in the datasheet and is wired to `-12V`.

**How to check.** Ground-like pin names against the grounds of the power structure (`NET-5`). A buck converter wired as an inverting one has its ground pins on the negative output and its inductor from the switching node to ground. That is correct, so the check does not report those pins.

An isolated ground needs no ground name of its own. A net counts as one when an isolation barrier (an isolator, an isolated converter, an optocoupler, a transformer) keeps it apart from a named ground, and at least two parts say it is a ground: by a ground pin on it, or as the isolator whose side it is. With one part alone the net is still reported, because that part can be the miswired one. One finding lists all ground pins on a net.

**Fix.** Correct the symbol or the wiring; declare an isolated ground as a ground in the project when the check cannot see its barrier; waive negative supplies.

**References.** KiCad "Ground pin not connected to ground net" (`ground_pin_not_ground`, new in 10.0); catalogue `SHORT-5`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-14` reports on it.

### `wire-14_ground_pin_not_ground`

<div class="berc-sheet" markdown>
![The test schematic wire-14_ground_pin_not_ground](../../assets/schematics/wire-14_ground_pin_not_ground.svg#only-light){ width="2780" }
![The test schematic wire-14_ground_pin_not_ground](../../assets/schematics/wire-14_ground_pin_not_ground-dark.svg#only-dark){ width="2780" }
</div>

```text
  error      WIRE-14 #kmq   U1.2 (GND) is on /SW, which is a ground only by its ground pins, joined to no named ground
                            net /SW, part U1, pin U1.2
                            fix: correct the symbol or the wiring; declare an isolated ground as a ground; waive a real negative supply
```

WIRE-14 also fires on the test schematics of other checks: `ana-26_switch_supply`, `bat-1_bare_cells`, `bat-6_low_lockout`, `conn-8_micro_hdmi_pinout`, `dec-7_regulator_caps`, `drv-13_switched_ground`, `eth-10_power_class`, `eth-10_powered_device`, `gnd-3_split_ground_joints`, `lib-19_hidden_pins`, `name-11_negative_regulators`, `short-5_supply_pins_swapped`, `wire-8_open_pins`.

<!-- berc:generated-end -->
