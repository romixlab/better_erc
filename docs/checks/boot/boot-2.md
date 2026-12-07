# `BOOT-2` Strapping pin shared with a signal that another device may drive at reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-9, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Strap pins, reset-time states of the other drivers.

**What it catches.** A strap pin that also connects to an output of another part which may be active during the latch window: a USB-UART bridge on ESP32 GPIO0, a card or display on an i.MX boot config pin, a clock output, a PHY LED whose pull sets its own strap.

**Why it matters.** The strap's resistor sets the level only if nothing else drives the pin while it is sampled. Another part that powers up first, runs its own reset sequence, or outputs a clock overrides it.

**Example.** ESP32 GPIO0 used as the RMII reference clock input from an Ethernet PHY: the clock runs during power-up and can latch GPIO0 low, so the chip enters download mode (ESP32 checklist, Ethernet MAC). The same shape on a LAN8720A: an LED from LED1 to VDD2A is a pull-up on the REGOFF strap, which turns the PHY's internal regulator off (LAN8720A §3.7.3).

**How to check.** For each strap pin, follow its net to every other output (`NET-10`) and evaluate whether that output can be active during the latch window: powered (`NET-8`) and out of its own reset, with its reset state (`NET-9`).

**Fix.** Move the signal off the strap, gate it until after the latch (a buffer with OE, or the other part held in reset), or use a strong strap with a series resistor towards the other driver (`BOOT-9`).

**References.** ESP32 checklist (Strapping Pins, Ethernet MAC); LAN8720A §3.7, §3.7.3; ESP32 Table 3-2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
