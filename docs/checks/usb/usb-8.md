# `USB-8` CC resistor against the port role

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, IMP-6 |

**Data it needs:** graph, part classes, values, rails.

**Try it:** [Two resistors ask for power](https://berc.vhrd.tech/try/usb-c-resistors/), a page where you change a part and watch the finding.

<!-- berc:facts-end -->

**Looks at.** The power circuit around VBUS of each Type-C connector (regulators, load switches, transistors and diodes) and the pull resistors on its CC lines.

**What it catches.** Rp on a port that only sinks, or Rd on a port that only sources. On a pass-through between a receptacle and a plug, each connector with a power circuit of its own is judged by its own role.

**Why it matters.** CC termination is how the two ends decide who supplies VBUS and who is host. Rp on a sink port makes it look like a source: facing a real source nothing attaches (two Rp), facing another device both wait for the other to drive VBUS. Rd on a source port means it never sees an attach. On a pass-through each side faces a different partner, so a termination meant for the far device must sit on the side that faces it.

**Example.** A debug adapter with a receptacle for the user's computer and a plug for the device under test can switch a debug-accessory Rp (36 kΩ from 3.3 V on both CC lines, the default-current Rp). It is meant for the device, but sits on the receptacle's CC lines. Enabled, it presents Rp/Rp to a host that itself presents Rp. It belongs on the plug side.

**How to check.** Infer the role per port from the power circuit, never from the CC resistors. Where the power circuit shows none, a USB hub with part data tells it: the connector at its upstream port faces a host and takes Rd, one at a downstream port faces a device and takes Rp, unless a CC controller or both kinds of resistor sit on the lines. With linked boards the circuit of all of them counts. VBUS that only feeds a regulator or load switch is a sink; VBUS driven by the output of a load switch that does not conduct both ways, and feeding nothing, is a source. Follow CC through series resistors up to 1 kΩ and port protectors. On a sink, flag a pull-up of at most 100 kΩ to a rail, also one that a transistor or a controller pin switches on. On a source, flag a pull-down of 5.1 kΩ ±20 %. A port stays unjudged when it may do both: a bidirectional switch, a charger with OTG or boost, or another connector, a battery or an unknown supply on the nets around VBUS. Two connectors that share one VBUS are therefore left to the reviewer. Rd on a port whose VBUS is tied to a regulator is `BKF-11`, a missing Rd is `USB-1`. The 100 kΩ (`rp_max`) is a chosen value, not a figure of a standard: the largest Rp of the standard is 56 kΩ.

**Fix.** Rd on sinks, Rp on sources (Table 4-27 values for the pull-up voltage used), a DRP controller where the port must do both; on pass-throughs, terminate on the side of the partner that needs it.

**References.** Type-C §4.5.1.3 (CC functional models: source, sink, DRP), Table 4-9 (port interoperability), Table 4-10 (source perspective, Rd/Rd = Debug Accessory), Table 4-27 (Rp values); Wikipedia, USB-C "Debug Accessory Mode".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-8"]`, or for one run with `--set USB-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-8.rd` | 5100 ohm | the sink termination Rd |
| `USB-8.tolerance` | 0.2 | how far a pull-down may be from `rd` and still be an Rd, as a fraction |
| `USB-8.rp_max` | 100000 ohm | the largest pull-up taken for an Rp (56 kΩ is the largest the standard has) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-8` reports on it.

### `usb-8_cc_role`

<div class="berc-sheet" markdown>
![The test schematic usb-8_cc_role](../../assets/schematics/usb-8_cc_role.svg#only-light){ width="1627" }
![The test schematic usb-8_cc_role](../../assets/schematics/usb-8_cc_role-dark.svg#only-dark){ width="1627" }
</div>

```text
  error      USB-8 #1na     Type-C J1 only sinks VBUS (VBUS feeds U1), but CC has the pull-up R11 and R12 (Rp): the port looks like a source, and a real source facing it never turns VBUS on
                            part J1, part R11, part R12
                            related: net /VBUS_1, part U1
                            R11 = 56 kΩ (sch usb-8_cc_role.kicad_sch)
                            R12 = 56 kΩ (sch usb-8_cc_role.kicad_sch)
                            rp_max = 100 kΩ (derived USB-8 default)
                            fix: 5.1 kΩ from each CC pin to GND (Rd) in place of the pull-up
  error      USB-8 #bes     Type-C J2 only sources VBUS (U2 drives VBUS), but CC has the pull-down R21 and R22 (Rd): the port looks like a sink and never sees a device attach
                            part J2, part R21, part R22
                            related: net /VBUS_2, part U2
                            R21 = 5.1 kΩ (sch usb-8_cc_role.kicad_sch)
                            R22 = 5.1 kΩ (sch usb-8_cc_role.kicad_sch)
                            rd = 5.1 kΩ (derived USB-8 default)
                            tolerance = 0.2 (derived USB-8 default)
                            fix: a pull-up on each CC pin (Rp: 56 kΩ to 5 V for the default current) in place of Rd
```

### `usb-8_hub_ports`

<div class="berc-sheet" markdown>
![The test schematic usb-8_hub_ports](../../assets/schematics/usb-8_hub_ports.svg#only-light){ width="3391" }
![The test schematic usb-8_hub_ports](../../assets/schematics/usb-8_hub_ports-dark.svg#only-dark){ width="3391" }
</div>

```text
  error      USB-8 #8vq     Type-C J1 faces a host (upstream port of U1), but CC has the pull-up R1 and R2 (Rp): the port looks like a source, and a real source facing it never turns VBUS on
                            part J1, part R1, part R2
                            related: net /VBUS_1, part U1
                            R1 = 56 kΩ (sch usb-8_hub_ports.kicad_sch)
                            R2 = 56 kΩ (sch usb-8_hub_ports.kicad_sch)
                            rp_max = 100 kΩ (derived USB-8 default)
                            fix: 5.1 kΩ from each CC pin to GND (Rd) in place of the pull-up
  error      USB-8 #5bw     Type-C J2 faces a device (downstream port of U1), but CC has the pull-down R3 and R4 (Rd): the port looks like a sink and never sees a device attach
                            part J2, part R3, part R4
                            related: net +5V, part U1
                            R3 = 5.1 kΩ (sch usb-8_hub_ports.kicad_sch)
                            R4 = 5.1 kΩ (sch usb-8_hub_ports.kicad_sch)
                            rd = 5.1 kΩ (derived USB-8 default)
                            tolerance = 0.2 (derived USB-8 default)
                            fix: a pull-up on each CC pin (Rp: 56 kΩ to 5 V for the default current) in place of Rd
```

### `usb-8_linked_board`

<div class="berc-sheet" markdown>
![The test schematic usb-8_linked_board](../../assets/schematics/usb-8_linked_board.svg#only-light){ width="1377" }
![The test schematic usb-8_linked_board](../../assets/schematics/usb-8_linked_board-dark.svg#only-dark){ width="1377" }
</div>

```text
  error      USB-8 #reb     Type-C usb/J2 only sinks VBUS (VBUS feeds U1), but CC has the pull-up usb/R1 and usb/R2 (Rp): the port looks like a source, and a real source facing it never turns VBUS on
                            part usb/J2, part usb/R1, part usb/R2
                            related: net /VBUS_A = usb/VBUS_A, part U1
                            usb/R1 = 36 kΩ (sch usb.kicad_sch)
                            usb/R2 = 36 kΩ (sch usb.kicad_sch)
                            rp_max = 100 kΩ (derived USB-8 default)
                            fix: 5.1 kΩ from each CC pin to GND (Rd) in place of the pull-up
```

<!-- berc:generated-end -->
