# `BOOT-10` FPGA configuration pins floating or without the required pulls

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, IMP-10 |

<!-- berc:facts-end -->

**Looks at.** Configuration pin roles and pull rules per family.

**What it catches.** Mode select pins (MSEL, CFG, M[2:0], CFGMDN), PROGRAM_B/nCONFIG/PROGRAMN, INIT_B/nSTATUS/INITN, DONE/CONF_DONE, PUDC_B and nCE/nCEO left floating or without the pulls the configuration guide requires.

**Why it matters.** FPGA configuration is a handshake on open-drain and weakly pulled pins. Lattice ECP5: CFGMDN has weak internal pull-ups, a low needs an external pull-down under 500 Ω, 4.7 kΩ pull-ups are recommended; PROGRAMN, INITN and DONE have weak pulls or are open drain; the MSPI chip select needs 4.7 kΩ and MCLK 1 kΩ (FPGA-TN-02039 §4.6). AMD 7-series have the same set under other names (UG470). Missing pulls give an FPGA that configures on the bench and not in the cold, or a DONE that never reaches the level a supervisor waits for.

**Example.** An ECP5 board with CFGMDN[2:0] tied to GND through 10 kΩ "pull-downs": against the internal pull-ups and leakage the pins read high on some parts, the FPGA tries slave serial instead of master SPI and never configures.

**How to check.** Configuration roles per pin from the vendor's pin file (`IMP-10`), pull rules per family as part data (`NET-7`); each required pull present, of the right direction and within the stated value.

**Fix.** The pulls from the configuration guide's reference schematic, with values as stated there.

**References.** FPGA-TN-02039 §4.6.1-4.6.4 and the notes under its pin table; UG470.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
