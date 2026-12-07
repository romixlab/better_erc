# `RF-4` Suggest an inline RF test connector

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** RF nets, connector classes.

**What it catches.** An RF path from radio to on-board antenna with no switched coaxial test connector (Murata MM8130 "SWF" class, Hirose MS-156 class) or other conducted test access.

**Why it matters.** Conducted measurements (output power, frequency offset, harmonics, sensitivity) are what certification labs and bring-up need, and Espressif's own tuning procedure measures the frequency offset of a TX tone with a spectrum analyser. Without a test port the only access is soldering a pigtail onto the matching network, which changes what you measure. A switch connector disconnects the antenna when the probe is inserted and is nearly transparent otherwise.

**Example.** An ESP32-C3 board with a PCB antenna: tuning the 40 MHz crystal load capacitors to ±10 ppm, as Espressif asks, needs the RF signal on an analyser. With a switch connector between the matching network and the antenna that is one probe; without it, it is rework on every board measured.

**How to check.** For each RF path ending at an antenna part, look for an RF connector or test connector on the path; if none, suggest one. Paths that already end at an RF connector need nothing.

**Fix.** A switched test connector in series between the chip matching network and the antenna matching network, on the 50 Ω section. On space-limited boards, at least a footprint for a pigtail (a 0 Ω that can be turned).

**References.** ESP32-C3 HDG §1.3.5 (frequency-offset tuning with an analyser), §1.3.6 (RF tuning with a network analyser); ESP32-S3-WROOM-1 DS §7 "RF Characteristics" (RF data measured at the antenna port, where the RF cable is connected).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
