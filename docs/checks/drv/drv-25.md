# `DRV-25` Relay contact loaded beyond its rating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-2, NET-5 |

**Missing:** ratings at AC; contacts of solid-state relays and of mechanical switches.

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The contacts of relays whose ratings are in the part data, with the supply, the current and the kind of the load.

**What it catches.** A DC voltage, a current or a power above what the contact may switch. A motor, a coil or a filament lamp above its own rating or, without one, above a share of the resistive rating. A current so small that the contact does not stay clean. As candidates: a load that no rating covers, and a motor or a coil with no suppressor.

**Why it matters.** An arc at DC has no zero crossing that puts it out, so a contact for 250 V AC often switches only 30 V DC. An inductive load feeds the arc, and a motor or a cold lamp takes many times its current at the start and welds the contact. A power contact needs the opposite too: some current and voltage to break through the film on its silver. Without it the resistance rises, and a signal fails from time to time.

**Example.** A relay marked 10 A reads a door switch with a 10 kΩ pull-up to 3.3 V. Its datasheet gives 100 mA at 5 V DC as the smallest load. After a few months the input reads open.

**How to check.** The part data names the pads of each contact (`[[part.contact]]`), the ratings at DC (`[[part.contact_load]]`) and the limits (`contact_switch_voltage`, `contact_switch_current`, `contact_switch_power`, `contact_current_min`). The voltage is that of the supply at the contact, or behind a contact to ground, of the supply at the load. The current is the `current` of the load's net in the project file. For the smallest current, what the resistors on the net take counts too, where nothing else is on it. A datasheet gives the smallest load as a current at a voltage (`contact_voltage_min`). Above that voltage a smaller current may do, so the contact is then only a candidate, also where the voltage is not known. The kind is the net's `load` in the project file, else the class of the part: a motor, a solenoid or another relay's coil.

Above a limit, or above a rating for the same kind of load at the same or a lower voltage, is an error. Where the datasheet has no rating for the kind, the limit is a share of the resistive rating: `inductive_share` (0.4), `motor_share` (0.2) and `lamp_share` (0.1). They come from the derating of ECSS for spacecraft, so above them is a warning. A relay without contact data is left out. Where the voltage is not known or the current is not stated, only the limits that do without it are compared. A motor or a coil without a suppressor is not listed for a contact between a supply and ground, because `DRV-26` reports the arc there.

**Fix.** A relay whose contact is rated for the load at DC, or a MOSFET. For a small current, a signal relay with gold-plated contacts, or a resistor that draws the smallest current.

**References.** ECSS-Q-ST-30-11C table 6-24 (relays and switches: shares for inductive, motor and filament loads, smallest contact current); EasyEDA schematic checklist, C-IND-08 (contact voltage and current) and C-IND-10 (suppression).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-25"]`, or for one run with `--set DRV-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-25.inductive_share` | 0.4 | the share of its resistive rating that a contact may switch of an inductive load, where the datasheet has no inductive rating |
| `DRV-25.motor_share` | 0.2 | the same for a motor |
| `DRV-25.lamp_share` | 0.1 | the same for a filament lamp |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-25` reports on it.

### `drv-25_relay_contacts`

```text
  error      DRV-25 #3q8    the contact of K1 at /M1 switches 5 A, above the 2 A its contacts are rated for
                            net /M1, part K1
                            related: net +24V, part M1
                            /M1 current = 5 A (project drv-25_relay_contacts.berc.toml nets."/M1".current)
                            /M1 load = a motor (derived kind of load from the class of the part)
                            K1 largest current = 2 A (R7002 contact specifications p. 8) (datasheet R7002 contact specifications p. 8)
                            fix: a relay whose contact is rated for this load at this DC voltage, or a MOSFET
                            input in1:3cdc18157c1582ff
  error      DRV-25 #66y    the contact of K2 at /VALVE2 switches 4.5 A at 30 V of an inductive load, above the contact rating of 4 A at 30 V
                            net /VALVE2, part K2
                            related: net +30V, part SOL2
                            /VALVE2 current = 4.5 A (project drv-25_relay_contacts.berc.toml nets."/VALVE2".current)
                            /VALVE2 load = an inductive load (derived kind of load from the class of the part)
                            K2 contact rating = 4 A at 30 V (K100-E1-08 ratings p. 1, 4 A at 30 VDC) (datasheet K100-E1-08 ratings p. 1, 4 A at 30 VDC)
                            fix: a relay whose contact is rated for this load at this DC voltage, or a MOSFET
                            input in1:b699343808bf375f
  warning    DRV-25 #v8x    the contact of K3 at /M3 switches 2 A of a motor, above 1.6 A, 0.2 of its resistive rating of 8 A: its datasheet has no rating for such a load (estimate)
                            net /M3, part K3
                            related: net +24V, part M3
                            /M3 current = 2 A (project drv-25_relay_contacts.berc.toml nets."/M3".current)
                            /M3 load = a motor (derived kind of load from the class of the part)
                            K3 share of the resistive rating = 0.2 of 8 A (K100-E1-08 ratings p. 1, 8 A at 30 VDC) (assumed DRV-25.motor_share)
                            fix: a relay whose contact is rated for this load at this DC voltage, or a MOSFET
                            input in1:3d9964b8db493927
  warning    DRV-25 #335    the contact of K4 at /SENSE4 switches 500 µA, below the 100 mA that its contacts need: too little to clean them, so their resistance rises with time
                            net /SENSE4, part K4
                            related: net GND
                            K4 smallest contact current = 100 mA (K100-E1-08 characteristics p. 2, failure rate P level, reference value, 100 mA at 5 VDC) (datasheet K100-E1-08 characteristics p. 2, failure rate P level, reference value, 100 mA at 5 VDC)
                            fix: a signal relay with gold-plated contacts, or a load resistor that draws the smallest current
                            input in1:316530b15cf69f69
  warning    DRV-25 #vmf    the contact of K6 at /HEAT6 switches 9 A at 24 V of a resistive load, which no contact rating covers: the nearest one is 8 A at 30 V
                            net /HEAT6, part K6
                            related: net +24V
                            /HEAT6 current = 9 A (project drv-25_relay_contacts.berc.toml nets."/HEAT6".current)
                            /HEAT6 load = a resistive load (project drv-25_relay_contacts.berc.toml nets."/HEAT6".load)
                            K6 contact rating = 8 A at 30 V (K100-E1-08 ratings p. 1, 8 A at 30 VDC) (datasheet K100-E1-08 ratings p. 1, 8 A at 30 VDC)
                            fix: a relay whose contact is rated for this load at this DC voltage, or a MOSFET
                            input in1:7c57d18eb7251e28
  warning    DRV-25 #f66    the contact of K5 at /M5 opens the current of a motor with no diode, TVS or RC across the load or the contact: the arc wears the contact
                            net /M5, part K5
                            related: net +24V, part M5
                            /M5 current = 1 A (project drv-25_relay_contacts.berc.toml nets."/M5".current)
                            /M5 load = a motor (derived kind of load from the class of the part)
                            fix: a diode or a TVS across the load at DC, or an RC across the contact
                            input in1:dcff4ad76cf65824
```

<!-- berc:generated-end -->
