# `DRV-25` Relay contact loaded beyond its rating

<!-- berc:facts (written by `just book`) -->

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

<!-- berc:generated-end -->
