# `PAS-42` Converter behind an undamped input filter

<!-- berc:facts (written by `just book`) -->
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
<!-- berc:generated-end -->
