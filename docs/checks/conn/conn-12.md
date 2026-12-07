# `CONN-12` Connector voltage rating below the net it carries

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Connector voltage rating (part data), net voltages.

**What it catches.** A connector whose rated voltage is below the highest voltage of any net on it.

**Why it matters.** Fine-pitch connectors are rated for low voltages because their contacts sit a fraction of a millimetre apart: above the rating the insulation, creepage and clearance inside the housing are not qualified, and with humidity, dust or a transient the gap can track or arc. It is also a safety question once the voltage leaves the extra-low range.

**Example.** A 48 V PoE supply (a PSE output reaches 57 V) routed to a daughterboard over a 0.5 mm FPC connector rated 50 V AC/DC.

**How to check.** Net voltages from the rail names (`NET-5`) or the project (`CFG-2`), the connector's rated voltage from part data; flag nets above it.

**Fix.** A connector rated for the voltage, or the high-voltage net moved to its own connector.

**References.** The connector's datasheet (rated voltage); IEC 62368-1 (clearance and creepage); IPC-2221 (conductor spacing).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
