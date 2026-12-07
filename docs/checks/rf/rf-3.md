# `RF-3` Suggest DC block caps between RF parts

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** RF nets, pin roles with DC level (library).

**What it catches.** Two RF parts (radio, switch, LNA, filter, connector, antenna) joined by an RF net with no series capacitor between them.

**Why it matters.** Many RF pins carry a DC level: a radio's PA output biased through its choke, an RF switch that needs its ports at 0 V or at a set bias, an LNA input on its own bias, an active-antenna feed. Joining two of them directly lets one part's bias flow into the other, shifts operating points, or shorts the bias through an antenna that is a DC short (an inverted-F is grounded at one end). A series capacitor of a few tens of pF is close to a short at GHz and an open at DC, and is the usual series element of the π network anyway.

**Example.** u-blox's component list for MAX-M10S has a 47 pF C0G "DC block" (C18) next to the 10 nF bias-T capacitor (C14) and the DC infeed inductor (L3) that put the active-antenna supply on the RF line. The module's RF_IN is DC-blocked inside; an external SAW filter or LNA added in front of it, as u-blox suggests for cellular products, may not be, and then needs its own series capacitor.

**How to check.** On each RF net between two RF-role pins, look for a series capacitor; skip pins the part data marks as DC-blocked internally (`NET-7`).

**Fix.** A series C0G capacitor (tens of pF at 2.4 GHz, more at sub-GHz) as the series element of the matching network, or confirm from both datasheets that the pins are DC-blocked internally.

**References.** MAX-M10S IM §1.3 pin assignment (RF_IN "DC blocked internally"), Table 52 (C18 DC block); AN058 §3.4 (DC-block cap in the π network); Wikipedia, Bias tee.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
