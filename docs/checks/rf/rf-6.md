# `RF-6` Radio crystal or TCXO tolerance looser than the radio requires

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Crystal tolerance (MPN), the radio's frequency budget.

**What it catches.** The reference crystal or TCXO of a radio whose total frequency error (initial tolerance plus temperature drift plus ageing plus load pulling) is wider than what that radio and its protocol allow.

**Why it matters.** The radio's carrier is synthesised from the crystal, so a 20 ppm crystal error is a 20 ppm carrier error: 48 kHz at 2.4 GHz. Every protocol bounds that (TI quotes ±40 ppm for Bluetooth LE and 802.15.4), and some chips ask for much tighter: Espressif wants ±10 ppm on the ESP32-C3's 40 MHz crystal. Narrow-band LoRa at high spreading factor tolerates only ±50 ppm between transmitter and receiver at SF12, and Semtech expects about ±30 ppm on the end device over all conditions and lifetime. Out of budget, links work on the bench at 25 °C and drop in the cold or after a year. The generic `CLK-19` checks crystals in general; this one uses the radio's budget.

**Example.** A 40 MHz 3225 crystal with ±20 ppm initial tolerance and ±30 ppm over temperature on an ESP32-C3: in total far outside the ±10 ppm Espressif asks for, and Wi-Fi connections fail at temperature extremes. On an SX1262 LoRaWAN node running SF12, a cheap crystal instead of the TCXO the reference design uses.

**How to check.** Decode the crystal's tolerance and stability from its MPN or part data, sum them as SWRA495L Equation 9 does, and compare with a per-radio limit table (ESP32-C3 ±10 ppm, BLE ±40 ppm, ...).

**Fix.** A tighter crystal, a TCXO (SX126x drives one from DIO3), or load capacitors trimmed on the real board to take the initial offset out.

**References.** ESP32-C3 HDG §1.3.5; SWRA495L §3.2 (Equation 9), §3.2.1 (±40 ppm for BLE and 802.15.4); SX1261/2 DS §3.4 (±30 ppm LoRaWAN), Table 3-8 (FERR_L), §4.1.4 (TCXO control block).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
