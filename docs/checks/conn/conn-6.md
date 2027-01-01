# `CONN-6` Spare connector pins that could carry power

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The contacts left open on each connector with a pinout of the board's own, its contact rating (`contact_current` under `[connectors.REF]` in the project file, else in the [part data](../../part-database.md)), the current of each supply and ground net (`current` under `[nets]`), and the number of contacts on each net.

**What it catches.** A connector with open contacts while a supply or ground net loads its own contacts close to their rating.

**Why it matters.** Contact resistance is milliohms per pin and grows with wear and corrosion; a pin near its rating heats up, and the heat ages the contact further. A spare pin costs nothing at design time and halves the current per contact. More ground pins also lower the return impedance for all signals (`CONN-10`).

**Example.** A 0.5 mm FPC to a display module, 0.5 A per contact in its datasheet: backlight supply 1 A on two pins, its ground on two pins, and four pins left NC. Doubling both to four pins puts each contact at 0.25 A.

**How to check.** The current of each contact is found as in `CONN-11`: the stated current of a net whose whole current goes through the connector, divided by the number of its contacts, and the same for the ground, which carries the sum of the supplies the connector brings in, redundant ones counted once. The check reports a net above `max_share` (0.7, a chosen value) of the contact rating when the connector has at least one contact that is not connected. Shell and mounting pins do not count.

Above the rating itself `CONN-11` reports. Not judged: a connector without a stated rating, a net without a stated current, and a connector whose pins a standard or the part it mates with fixes.

**Fix.** Give the spare pins to the power and ground nets that carry the most current; keep them evenly spread so the current shares (TE, Specifying Current).

**References.** TE, Specifying Current (contact temperature rise, loading density); Johnson & Graham §9.9 (power handling features of connectors).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-6"]`, or for one run with `--set CONN-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-6.max_share` | 0.7 | the part of its rating a power contact may carry before spare contacts should take over some of the current |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-6` reports on it.

### `conn-6_rated_types`

<div class="berc-sheet" markdown>
![The test schematic conn-6_rated_types](../../assets/schematics/conn-6_rated_types.svg#only-light){ width="1528" }
![The test schematic conn-6_rated_types](../../assets/schematics/conn-6_rated_types-dark.svg#only-dark){ width="1528" }
</div>

```text
  suggestion CONN-6 #tch    J1 has 4 spare contacts while +5V_A puts 450 mA on one contact and GND puts 450 mA on one contact, close to the rating of 500 mA
                            net +5V_A, net GND, part J1
                            J1 contact rating = 500 mA (partdb builtin:gct/ffc2a32.toml FFC2A32)
                            max_share = 0.7 (derived CONN-6 default)
                            +5V_A current = 450 mA (project conn-6_rated_types.berc.toml nets."+5V_A".current)
                            GND current = 450 mA (derived the current of +5V_A comes back through the connector's ground)
                            fix: connect the spare contacts to the supply and ground nets that carry the most current
                            input in1:85d38ec483272d0d
```

### `conn-6_spare_contacts`

<div class="berc-sheet" markdown>
![The test schematic conn-6_spare_contacts](../../assets/schematics/conn-6_spare_contacts.svg#only-light){ width="1846" }
![The test schematic conn-6_spare_contacts](../../assets/schematics/conn-6_spare_contacts-dark.svg#only-dark){ width="1846" }
</div>

```text
  suggestion CONN-6 #jgy    J1 has 2 spare contacts while +12V_A puts 800 mA on one contact and GND puts 800 mA on one contact, close to the rating of 1 A
                            net +12V_A, net GND, part J1
                            J1 contact rating = 1 A (project conn-6_spare_contacts.berc.toml connectors.J1.contact_current)
                            max_share = 0.7 (derived CONN-6 default)
                            +12V_A current = 800 mA (project conn-6_spare_contacts.berc.toml nets."+12V_A".current)
                            GND current = 800 mA (derived the current of +12V_A comes back through the connector's ground)
                            fix: connect the spare contacts to the supply and ground nets that carry the most current
                            input in1:170a0d9aba593c21
  suggestion CONN-6 #xrm    J5 has 1 spare contact while GND puts 900 mA on one contact, close to the rating of 1 A
                            net GND, part J5
                            related: net +12V_E, net +12V_F
                            J5 contact rating = 1 A (project conn-6_spare_contacts.berc.toml connectors.J5.contact_current)
                            max_share = 0.7 (derived CONN-6 default)
                            GND current = 900 mA (derived the current of +12V_E and +12V_F comes back through the connector's ground)
                            fix: connect the spare contacts to the supply and ground nets that carry the most current
                            input in1:6955c870e439a9a9
```

CONN-6 also fires on the test schematics of other checks: `conn-11_contact_margin`.

<!-- berc:generated-end -->
