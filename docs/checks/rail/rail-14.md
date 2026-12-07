# `RAIL-14` PGOOD output without a pull-up, or pulled to a rail that is not up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-8 |

<!-- berc:facts-end -->

**Looks at.** PG pin role (open drain), its pull-up and the pull-up rail's state.

**What it catches.** A power-good output (open drain) with no pull-up resistor on its net, or with one to a rail that is off when the signal is used (to sequence the next regulator, or read by an MCU that is not up yet).

**Why it matters.** An open-drain PG without a pull-up is always low (or floating): a sequencer waiting on it never releases the next rail, an MCU reads "power bad" forever. Pulled to the rail it is meant to sequence, it can never go high.

**Example.** B200A's RT5760 PG goes only to a test point TP1602; fine as long as nothing uses it, but the BOM also allows the RT5760C/D, which have no PG pin at all (pin 6 is NC). Using PG later means both a pull-up and pinning the BOM to the A/B variants.

**How to check.** For each PG / PGOOD pin (`NET-7`), a resistor to a rail on its net; that rail on in every state where PG is read (`NET-8`).

**Fix.** A pull-up (10-100 kΩ) to a rail that is up before PG is needed, usually the input or an always-on rail.

**References.** RT5760 pin description (PG: open drain with external pull-up), Table 1 PG Pin Status, Ordering Information.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
