# `PAS-33` Inductor self-resonance below the frequencies it blocks

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-23, NET-24, CFG-2 |

**Missing:** the band of a radio; filters in signal lines, for which no frequency to block is stated; the harmonics of a converter; most inductor series have no self-resonance in the part data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology.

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

## Settings

Set them in the project file under `[checks."PAS-33"]`, or for one run with `--set PAS-33.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-33.srf_share` | 0.7 | the highest frequency an inductor blocks well, over its self-resonant frequency |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-33` reports on it.

### `pas-33_self_resonance`

<div class="berc-sheet" markdown>
![The test schematic pas-33_self_resonance](../../assets/schematics/pas-33_self_resonance.svg#only-light){ width="3193" }
![The test schematic pas-33_self_resonance](../../assets/schematics/pas-33_self_resonance-dark.svg#only-dark){ width="3193" }
</div>

```text
  warning    PAS-33 #a9s    L1 SRP1265CC-6R8M resonates with its own capacitance at 13 MHz and feeds /LINE1, whose signal reaches 50 MHz: there it loads the line as a capacitor instead of blocking the signal
                            part L1
                            related: net /LINE1
                            /LINE1 speed = 100 MHz (project pas-33_self_resonance.berc.toml nets."/LINE1".speed)
                            L1 SRP1265CC-6R8M self-resonant frequency = 13 MHz (partdb builtin:bourns/srp1265cc.toml SRP1265CC-6R8M srf)
                            fix: an inductor whose self-resonant frequency is well above: a smaller inductance, a part made for high frequencies, or two different inductors in series
                            input in1:4dcc19757c8d7641
  warning    PAS-33 #xg0    L3 RLB0914-471KL resonates with its own capacitance at 1.8 MHz and is to keep back the ripple of U3 at 2 MHz: there and above it passes the ripple as a capacitor
                            part L3
                            related: part U3
                            U3 switching frequency = 2 MHz (datasheet DS44123 p. 5)
                            L3 RLB0914-471KL self-resonant frequency = 1.8 MHz (partdb builtin:bourns/rlb0914.toml RLB0914-471KL srf)
                            fix: an inductor whose self-resonant frequency is well above: a smaller inductance, a part made for high frequencies, or two different inductors in series
                            input in1:5f42d35f6790f96b
  warning    PAS-33 #zev    L7 NRS5030T100MMGJ resonates with its own capacitance at 20 MHz and feeds /LINE7, whose signal reaches 50 MHz: there it loads the line as a capacitor instead of blocking the signal
                            part L7
                            related: net /LINE7
                            /LINE7 speed = 100 MHz (project pas-33_self_resonance.berc.toml nets."/LINE7".speed)
                            L7 NRS5030T100MMGJ self-resonant frequency = 20 MHz (partdb builtin:taiyo-yuden/nrs.toml NRS5030T100MMGJ srf)
                            fix: an inductor whose self-resonant frequency is well above: a smaller inductance, a part made for high frequencies, or two different inductors in series
                            input in1:7a41371826e1481f
```

<!-- berc:generated-end -->
