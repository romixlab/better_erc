# `PAS-33` Inductor self-resonance below the frequencies it blocks

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-23, NET-24, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The inductor's role (choke, bias tee, EMI filter) and the frequencies involved, its SRF.

**What it catches.** An inductor used to block a frequency (an RF choke, a bias tee, a filter against a converter's harmonics) whose self-resonant frequency is at or below that frequency.

**Why it matters.** Above its SRF an inductor's winding capacitance dominates: it becomes a capacitor and passes what it should block. Large values in small cases have low SRFs; RF chip inductors specify SRF as a minimum about 15 to 20 % under the measured average, power inductors as a typical value, and the board's capacitance lowers it further.

**Example.** A 10 µH 0603 multilayer chip as a bias-tee choke at 900 MHz: its SRF is tens of MHz, so at 900 MHz it is a capacitor.

**How to check.** For inductors in roles `Choke`, `BiasTee` and `EmiFilter`, take the frequency to block (the net class, the RF band in the project, the converter's switching frequency and harmonics) and report when it is above 0.7 × SRF (configurable).

better_erc (`erc_checks/src/pas/pas_33.rs`) judges two places, where part data, a parts snapshot or the maker's series states the self-resonant frequency of the inductor:

- **An inductor that feeds DC into a line with a signal.** The project states the bit rate or clock of the line, or of the net behind its coupling capacitor (`speed` in `[nets]`). Bits that alternate make half the bit rate, and the inductor must block at least that.
- **An inductor between two rails with a switching converter on one side.** It must block the frequency of the converter. With several converters there, the slowest counts, and with converters on both sides nothing is reported.

The finding comes when the frequency is above `srf_share` of the self-resonance. An inductor of unknown self-resonance is not reported.

**Fix.** A smaller inductance with a higher SRF, an RF-rated part, or two inductors in series for broadband blocking.

**References.** CC363; CC469.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
