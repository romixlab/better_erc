# `DRV-26` Changeover contact between a supply and ground

<!-- berc:facts (written by `just book`) -->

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

<!-- berc:generated-end -->
