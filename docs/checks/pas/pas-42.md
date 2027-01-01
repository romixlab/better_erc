# `PAS-42` Converter behind an undamped input filter

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24 |

**Missing:** a bulk capacitor whose series resistance or size is too small to damp, common-mode chokes, filters of several stages, loads from part data.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, passive technology. **Folds in:** [`PAS-35`](pas-35.md), [`PAS-16`](pas-16.md), [`PIN-6`](../pin/pin-6.md).

<!-- berc:facts-end -->

**Looks at.** An inductor or ferrite bead that alone feeds one or more switching converters, the capacitors behind it, the lowest input voltage and the stated output currents.

**What it catches.** An input filter of an inductance and ceramic capacitors in which nothing takes the energy out, in front of a converter that draws enough power to keep it ringing.

**Why it matters.** A switching converter draws constant power. When its input voltage falls, its input current rises, so it acts as a negative resistance of V²/P. At the filter's resonance this resistance puts energy into the filter. When the losses of the filter are smaller, the input voltage oscillates, often only at the lowest input voltage and full load.

**Example.** A 12 V input has 10 µH and 10 µF of ceramics in front of a converter of 20 W. The converter is a negative resistance of 7.2 Ω. With 0.1 Ω of losses the filter has 10 Ω at its resonance, and the input oscillates at about 16 kHz.

**How to check.** To the first order, a filter with inductance L, capacitance C and series resistance R has the impedance L/(C·R) at its resonance. It has to be smaller than V²/P at the lowest input voltage and the highest power. This is a necessary condition, not a proof: the margin over all frequencies needs a simulation or a measurement.

The check takes R as the stated DC resistance of the inductor plus 5 mΩ (`esr`) for the ceramics. Without a stated DC resistance it takes 0.1 Ω (`resistance`), and the finding is a candidate. Both defaults are chosen values. The power is the stated current of each output (`current` under `[nets]` in the project file) times its voltage, without the converter's losses. Without a stated current the check says what is missing.

These keep the check quiet:

- a capacitor at the converter's side that is not known to be ceramic;
- a resistor across the inductor;
- a resistor up to 10 Ω (`PAS-35.damping_max`) in series with a capacitor at least as large as the others together;
- a second way for power to come to the converter.

**Fix.** An electrolytic or polymer capacitor beside the ceramic ones, with several times their capacitance and a series resistance between L/(C·V²/P) and V²/P; or a resistor in series with a large ceramic capacitor; or a smaller inductance.

**References.** R. D. Middlebrook, *Input Filter Considerations in Design and Application of Switching Regulators*, IEEE Industry Applications Society Annual Meeting, 1976.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-42"]`, or for one run with `--set PAS-42.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-42.resistance` | 0.1 Ω | the DC resistance taken for an inductor or bead that states none |
| `PAS-42.esr` | 0.005 Ω | the series resistance of the ceramic capacitors together |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-42` reports on it.

### `pas-42_input_filters`

<div class="berc-sheet" markdown>
![The test schematic pas-42_input_filters](../../assets/schematics/pas-42_input_filters.svg#only-light){ width="3292" }
![The test schematic pas-42_input_filters](../../assets/schematics/pas-42_input_filters-dark.svg#only-dark){ width="3292" }
</div>

```text
  warning    PAS-42 #txk    nothing damps the input filter of U1 (L1 with the ceramic C1 on /IN_1): at its resonance it has 22.2 Ω, more than the 9.6 Ω of negative resistance that a converter drawing 15 W at 12 V is, so the input can oscillate
                            net /IN_1, part L1
                            related: net +12V, net /OUT_1, part C1, part U1
                            L1 inductance = 10 µH (derived the inductor's value)
                            capacitance = 4.7 µF (derived C1 together)
                            L1 resistance = 91 mΩ (datasheet Taiyo Yuden spec sheet: SMD power inductors, NR series S type, NRS5030T100MMGJ (20 Aug 2013), p. 1)
                            series resistance of the capacitors = 5 mΩ (derived PAS-42 default)
                            /IN_1 lowest voltage = 12 V (derived +12V through L1)
                            /OUT_1 current = 3 A (project pas-42_input_filters.berc.toml nets."/OUT_1".current)
                            fix: an electrolytic or polymer capacitor of several times 4.7 µF beside the ceramic ones, with a series resistance between 222 mΩ and 9.6 Ω; or a resistor of that size in series with a ceramic capacitor as large
                            input in1:3789755f824bb60a
  warning    PAS-42 #1n9    nothing damps the input filter of U2 (L3 with the ceramic C3 on /IN_2): at its resonance it has 20.3 Ω, more than the 9.6 Ω of negative resistance that a converter drawing 15 W at 12 V is, so the input can oscillate
                            net /IN_2, part L3
                            related: net +12V, net /OUT_2, part C3, part U2
                            L3 inductance = 10 µH (derived the inductor's value)
                            capacitance = 4.7 µF (derived C3 together)
                            L3 resistance = 100 mΩ (assumed PAS-42.resistance)
                            series resistance of the capacitors = 5 mΩ (derived PAS-42 default)
                            /IN_2 lowest voltage = 12 V (derived +12V through L3)
                            /OUT_2 current = 3 A (project pas-42_input_filters.berc.toml nets."/OUT_2".current)
                            fix: an electrolytic or polymer capacitor of several times 4.7 µF beside the ceramic ones, with a series resistance between 222 mΩ and 9.6 Ω; or a resistor of that size in series with a ceramic capacitor as large
                            input in1:be4d5bbe6139217d
```

<!-- berc:generated-end -->
