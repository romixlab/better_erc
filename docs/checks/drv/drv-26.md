# `DRV-26` Changeover contact between a supply and ground

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** Each pole of a relay or a mechanical switch with two fixed contacts, and what those are on.

**What it catches.** A load on the moving contact, a supply on one fixed contact and ground on the other, as in a motor brake or a motor reversed with two contacts.

**Why it matters.** When the contact leaves the supply, it draws an arc. If the arc still burns when the contact arrives at ground, it joins the two fixed contacts, and the supply is shorted through it. The contact welds or burns away, and the fuse blows.

**Example.** A changeover relay puts a 24 V motor on the supply to run and on ground to brake. At the first stop under full load the arc reaches the ground contact, and the relay is welded.

**How to check.** The pole comes from the part data, from the contact numbers of EN 50005 (11, 12 and 14 beside a coil at A1 and A2), or from the symbol of a switch. A fixed contact counts straight on the supply or ground, or behind a fuse or a ferrite. From `arc_volts` (10 V) between the two contacts it is reported. Below that, only with a stated `current` of the load from `arc_amperes` (0.1 A). At a higher voltage a load below that current, stated or set by resistors alone, is left out: ECSS is stricter there. The gate of a MOSFET and a logic input take no current, and a capacitor takes only a pulse when the contact closes. A resistor in either fixed contact limits the arc, and a supply of unknown voltage decides nothing, so both are left out too.

Some relays are made for reversing motors, and their datasheets say so, usually for 12 V. Waive the finding with the place in the datasheet.

**Fix.** A resistor in the ground contact, or one contact for the supply and another for ground that closes only after the arc is out.

**References.** ECSS-Q-ST-30-11C clause 6.25.3 e and f (no changeover of a load between supply and ground, and the limits of 10 V and 0.1 A).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-26"]`, or for one run with `--set DRV-26.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-26.arc_volts` | 10 V | the voltage between the two fixed contacts from which an arc can reach across |
| `DRV-26.arc_amperes` | 0.1 A | the load current from which an arc can reach across at a lower voltage too |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-26` reports on it.

### `drv-26_changeover_contacts`

<div class="berc-sheet" markdown>
![The test schematic drv-26_changeover_contacts](../../assets/schematics/drv-26_changeover_contacts.svg#only-light){ width="1924" }
![The test schematic drv-26_changeover_contacts](../../assets/schematics/drv-26_changeover_contacts-dark.svg#only-dark){ width="1924" }
</div>

```text
  warning    DRV-26 #rm5    K1 switches /M1 between +24V (24 V) and GND: an arc at the opening contact can reach the other one and short +24V to GND (estimate)
                            net /M1, part K1
                            related: net +24V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M1 = one pole (datasheet K100-E1-08 terminal arrangement p. 3, pad 4 on the changeover type only)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:af91f6b016ec83d4
  warning    DRV-26 #8x0    K2 switches /M2 between +24V (24 V) and GND: an arc at the opening contact can reach the other one and short +24V to GND (estimate)
                            net /M2, part K2
                            related: net +24V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M2 = one pole (derived contact numbers of EN 50005)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:af91f6b016ec83d4
  warning    DRV-26 #rt3    K3 switches /M3 between +24V (24 V) and GND: an arc at the opening contact can reach the other one and short +24V to GND (estimate)
                            net /M3, part K3
                            related: net +24V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M3 = one pole (datasheet K100-E1-08 terminal arrangement p. 3, pad 4 on the changeover type only)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:af91f6b016ec83d4
  warning    DRV-26 #ytq    K4 switches /M4 between +5V (5 V) and GND: an arc at the opening contact can reach the other one and short +5V to GND (estimate)
                            net /M4, part K4
                            related: net +5V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M4 = one pole (datasheet K100-E1-08 terminal arrangement p. 3, pad 4 on the changeover type only)
                            /M4 current = 500 mA (project drv-26_changeover_contacts.berc.toml nets."/M4".current)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:0bc3a9a4ca1698df
  warning    DRV-26 #9ts    SW1 switches /M5 between +24V (24 V) and GND: an arc at the opening contact can reach the other one and short +24V to GND (estimate)
                            net /M5, part SW1
                            related: net +24V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M5 = one pole (derived contacts of the switch from its symbol)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:af91f6b016ec83d4
  warning    DRV-26 #jrs    K9 switches /M9A and /M9B between +24V (24 V) and GND: an arc at the opening contact can reach the other one and short +24V to GND (estimate)
                            net /M9A, net /M9B, part K9
                            related: net +24V, net GND
                            voltage without an arc across = below 10 V (assumed DRV-26.arc_volts)
                            contacts at /M9A = one pole (datasheet R7002 pin configurations p. 3)
                            contacts at /M9B = one pole (datasheet R7002 pin configurations p. 3)
                            fix: a resistor in the ground contact, or a contact for the supply and another for ground that closes later
                            input in1:af91f6b016ec83d4
```

<!-- berc:generated-end -->
