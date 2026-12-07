# `BOOT-9` Strapping pin shared with a peripheral signal without a series resistor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-12, IMP-1 |

<!-- berc:facts-end -->

**Looks at.** Strap pins, what else is on the net.

**What it catches.** A strap pin that also carries a peripheral signal (an SD data line, a UART, an LED, a PHY input), with the peripheral connected directly instead of through a series resistor.

**Why it matters.** During the latch window the peripheral's input clamp, pull or leakage loads the strap; the strap resistor must win. A series resistor between the strap node and the peripheral keeps the peripheral's influence small during reset and costs little at signal speed. LAN8720A asks for an external strap resistor whenever a strap pin drives a load (LAN8720A §3.7).

**Example.** ESP32 GPIO2 (a boot-mode strap) wired straight to an SD card's D0 with its 10 kΩ pull-up: GPIO2 must be low or floating for download mode, and the card's pull-up makes flashing over UART fail until the card is removed.

**How to check.** Strap pins (`NET-12`) whose nets reach other parts' pins with no resistor between the strap node and those pins (`IMP-1`).

**Fix.** A series resistor (1-10 kΩ) towards the peripheral, the strap resistor on the controller side; or move one of the two functions.

**References.** LAN8720A §3.7; ESP32 Table 3-3; ESP32 checklist (Strapping Pins, SDIO).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
