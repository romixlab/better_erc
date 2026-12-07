# `PAS-20` Consumer-grade passives on an automotive design

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-24, CFG-2, CFG-7 |

<!-- berc:facts-end -->

**Looks at.** The board's intent, the passives' series and their AEC-Q200 status.

**What it catches.** Capacitors, resistors and inductors of commercial series (Murata GRM, TDK C, Yageo RC) on a project whose intent is automotive, where AEC-Q200 series exist (Murata GCM, TDK CGA, Yageo AC).

**Why it matters.** AEC-Q200 qualification covers temperature cycling, humidity, board flex and vibration at automotive levels and comes with change control; a commercial part may be the same die or may not. Customers and audits ask for it, and it is cheapest to choose at design time.

**Example.** An automotive CAN node with GRM capacitors throughout: the customer's PPAP asks for AEC-Q200 evidence on every passive.

**How to check.** Report passives whose series is not AEC-Q200 (series table, part-store `aec_q200`): a warning on a board whose intent is `automotive`, a suggestion on one whose intent is `industrial` or harsh (`vibration`, an `ambient` beyond −40 to 85 °C), nothing on other boards, and not run on a board that states no intent.

**Fix.** The AEC-Q200 series of the same vendor and size.

**References.** Y-AF and Y-RVP (automotive-grade series beside the commercial ones); KEM-FLEX (flex mitigation series AEC-Q200 qualified).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
