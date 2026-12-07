# `CONN-11` Connector pin current rating below the current on that pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Contact current rating (part data), current per net (project).

**What it catches.** A power or ground net whose current, divided over the pins that carry it, exceeds the contact rating of the connector.

**Why it matters.** The rating is the current at which the contact rises a set temperature (usually 30 °C) above ambient, often measured with a single contact in free air. In a housing full of loaded contacts, in a warm box, and after years of mating cycles the usable current is lower. A pin above its rating heats, oxidises, its resistance rises, and it heats more: a melted housing months after shipping.

**Example.** A 1.0 mm-pitch wire-to-board connector whose series datasheet rates 1 A per contact, carrying a 2 A motor supply on one pin and its return on one more: both pins run at twice their rating.

**How to check.** Per connector, the current of each power and ground net (project data, `CFG-2`, or a regulator's output rating as an upper bound) divided by its pin count, against the contact rating derated for the number of loaded contacts and the ambient.

**Fix.** More pins in parallel (`CONN-6`), a connector series with higher-rated contacts, or a separate power connector.

**References.** TE, Specifying Current (single-contact ratings, t-rise, loading density, end of design life); Johnson & Graham §9.9.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
