# `RF-7` Module ANT pin wired to an external antenna while the onboard antenna is selected

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Module variant data (which MPN has which antenna).

**What it catches.** A radio module variant with an onboard antenna whose ANT pin (or RF pad) is wired to a connector or external antenna on the base board, or a connector variant whose ANT pin goes nowhere; also both paths active at once on a module that selects its antenna with a 0 Ω.

**Why it matters.** Module families share one footprint across antenna variants, and purchasing swaps them. On the internal-antenna variant the RF signal usually is not on any pin, so the base board's u.FL connector and cable do nothing, and the PCB antenna radiates into whatever the board designer put around it, often a metal case chosen because an external antenna was planned. The opposite swap leaves the radio with no antenna at all (`RF-9`).

**Example.** u-blox NINA-W101 has no internal antenna and brings RF out on its ANT pin; NINA-W102 has a PIFA and its RF signal is not connected to any module pin. The two share a pin assignment. A board laid out for W101 with a u.FL to a panel antenna, built with W102 because it was in stock, has a dead connector and an internal antenna inside the metal enclosure u-blox warns against (it says to use W101 with an external antenna there). ESP32-S3-WROOM-1 (PCB antenna) vs -1U (connector on the module) is the same trap in another form.

**How to check.** Look up the module's MPN in the part data: antenna type and whether the ANT pin carries RF. If the variant has an onboard antenna and the ANT pin net reaches anything beyond a no-connect, or the variant has no antenna and the ANT pin is unconnected, report it.

**Fix.** Pin the MPN in the BOM to the variant the layout needs (no "or equivalent"), and mark the ANT pin no-connect on internal-antenna variants.

**References.** NINA-W10 DS §1.4.1-§1.4.3 (variants), §2.5 and §2.5.1 (antenna interface, metal enclosures), §3.2 (NINA-W101/W102 pin assignment); ESP32-S3-WROOM-1 DS §1 "Module Overview" (antenna options).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
