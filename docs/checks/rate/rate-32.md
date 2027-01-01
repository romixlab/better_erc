# `RATE-32` Surge stages without an impedance between them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-10, CFG-5 |

**Data it needs:** graph, part classes, values, rails, signal following, part data. **Folds in:** [`PIN-9`](../pin/pin-9.md), [`RATE-14`](rate-14.md).

<!-- berc:facts-end -->

**Looks at.** Gas discharge tubes and varistors, and the transient voltage suppressors (TVS) between the same two lines, with the resistance between the two parts. The voltages come from the part database, or from a value in volts.

**What it catches.** A gas discharge tube or varistor with a TVS behind it and nothing in the line between them. The TVS then clamps the line below the voltage at which the other part starts to conduct.

**Why it matters.** The two stages are meant to share the work: the TVS is fast and holds the line low, the gas tube is slow but takes thousands of amperes. The TVS turns on first. Only the voltage across an impedance between the two can lift the line at the gas tube to its sparkover voltage. Without that impedance the gas tube never fires, and the small TVS takes the whole surge until it fails.

**Example.** A 90 V gas tube and an SMBJ12CA sit straight on an RS-485 line. The TVS clamps at 19.9 V at its rated pulse current of 30.2 A, and the tube fires at 72 V at the earliest. With 10 Ω between them, the breakdown voltage of the TVS (13.3 V) and 60 V across the resistor make 73 V at the tube from 6 A on.

**How to check.** For each gas tube and varistor, find the TVS diodes between the same two lines, over links and resistors. Take the clamping voltage of the TVS at its rated pulse current and add the voltage across the resistors at that current. Compare the sum with the lowest sparkover voltage of the tube (the DC value, which is below the one for a fast pulse), or with the lowest voltage of the varistor at 1 mA. If the sum is lower, the TVS is past its rating before the other part takes anything.

With nothing between the parts this is a warning. With resistors between them that are too small it is a candidate: a pulse shorter than the rated one may be larger, and may fire the tube in time. An inductor, a ferrite bead or a fuse between the parts is an impedance, and the check says nothing. A value that gives only the nominal voltage counts with the widest tolerance: 25 % for a gas tube, 10 % for a varistor. If a voltage is not known, a note names the parts. A tube to another ground than the TVS is left out, and so is a spark gap in the copper, whose voltage no datasheet states.

**Fix.** A resistor, an inductor or a resettable fuse in the line between the two stages. Choose it so that the voltage across it at the rated pulse current of the TVS, with the clamping voltage added, is above the highest sparkover voltage.

**References.** H. W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), section 14.3.8 "Hybrid Protection Network". Bourns, 2035-xx-SM series datasheet, REV. R ([bourns.com](https://www.bourns.com/docs/product-datasheets/2035-xx-sm.pdf)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-32` reports on it.

### `rate-32_surge_stages`

<div class="berc-sheet" markdown>
![The test schematic rate-32_surge_stages](../../assets/schematics/rate-32_surge_stages.svg#only-light){ width="3077" }
![The test schematic rate-32_surge_stages](../../assets/schematics/rate-32_surge_stages-dark.svg#only-dark){ width="3077" }
</div>

```text
  warning    RATE-32 #js9   the gas discharge tube GD1 (2035-09-SM) and the TVS D1 (SMBJ12CA) protect /IN1 and GND with nothing between them: the TVS clamps at 19.9 V, and the gas discharge tube fires from 72 V at the earliest, so the TVS takes the whole surge
                            part D1, part GD1
                            related: net /IN1, net GND
                            GD1 is a = gas discharge tube (derived "gdt" in its symbol or description)
                            lowest voltage at which GD1 fires = 72 V (BOURNS-2035 characteristics p. 1, 100 V/s) (partdb builtin:bourns/2035.toml 2035)
                            D1 clamping voltage = 19.9 V (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            fix: a resistor, an inductor or a resettable fuse in the line between the gas discharge tube and the TVS, so that the voltage across it lifts the gas discharge tube to where it fires
                            input in1:21d140abbd4a1c8e
  warning    RATE-32 #bbj   the varistor RV1 (14D680K) and the TVS D2 (SMBJ24A) protect +24V and GND with nothing between them: the TVS clamps at 38.9 V, and the varistor conducts from 61 V at the earliest, so the TVS takes the whole surge
                            part D2, part RV1
                            related: net +24V, net GND
                            RV1 is a = varistor (derived "varistor" in its symbol or description)
                            lowest voltage at which RV1 conducts = 61 V (BOURNS-MOV14D electrical characteristics p. 1, 1 mA) (partdb builtin:bourns/mov-14d.toml MOV-14D)
                            D2 clamping voltage = 38.9 V (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            fix: a resistor, an inductor or a resettable fuse in the line between the varistor and the TVS, so that the voltage across it lifts the varistor to where it conducts
                            input in1:ac4a413a2d6f904b
  warning    RATE-32 #f6g   the gas discharge tube GD2 (2038-15-SM) and the TVS D3 (SMBJ12CA) protect /PAIR_A, /PAIR_B and GND with nothing between them: the TVS clamps at 19.9 V, and the gas discharge tube fires from 112.5 V at the earliest, so the TVS takes the whole surge
                            part D3, part GD2
                            related: net /PAIR_A, net /PAIR_B, net GND
                            GD2 is a = gas discharge tube (derived "gdt" in its symbol or description)
                            lowest voltage at which GD2 fires = 112.5 V (BOURNS-2038 characteristics p. 1, 100 V/s) (partdb builtin:bourns/2038.toml 2038)
                            D3 clamping voltage = 19.9 V (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            fix: a resistor, an inductor or a resettable fuse in the line between the gas discharge tube and the TVS, so that the voltage across it lifts the gas discharge tube to where it fires
                            input in1:6cb38f808094c81f
  warning    RATE-32 #wwn   the gas discharge tube GD2 (2038-15-SM) and the TVS D4 (SMBJ12CA) protect /PAIR_A, /PAIR_B and GND with nothing between them: the TVS clamps at 19.9 V, and the gas discharge tube fires from 112.5 V at the earliest, so the TVS takes the whole surge
                            part D4, part GD2
                            related: net /PAIR_A, net /PAIR_B, net GND
                            GD2 is a = gas discharge tube (derived "gdt" in its symbol or description)
                            lowest voltage at which GD2 fires = 112.5 V (BOURNS-2038 characteristics p. 1, 100 V/s) (partdb builtin:bourns/2038.toml 2038)
                            D4 clamping voltage = 19.9 V (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            fix: a resistor, an inductor or a resettable fuse in the line between the gas discharge tube and the TVS, so that the voltage across it lifts the gas discharge tube to where it fires
                            input in1:6cb38f808094c81f
  warning    RATE-32 #23q   the gas discharge tube GD3 (90V) and the TVS D5 (SMBJ12CA) protect /IN3 and GND with only R1 (470 mΩ) between them: at the rated pulse current of the TVS the gas discharge tube sees 34.094 V, and the gas discharge tube fires from 67.5 V at the earliest, so the TVS takes the whole surge
                            part D5, part GD3
                            related: net /IN3, net GND, part R1
                            GD3 is a = gas discharge tube (derived "gdt" in its symbol or description)
                            lowest voltage at which GD3 fires = 67.5 V (the value 90V, less 25 % for the sparkover voltage) (derived the value 90V, less 25 % for the sparkover voltage)
                            D5 clamping voltage = 19.9 V (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            rated pulse current = 30.2 A (VISHAY-SMBJ p. 2) (partdb builtin:vishay/smbj.toml SMBJ)
                            fix: a resistor, an inductor or a resettable fuse in the line between the gas discharge tube and the TVS, so that the voltage across it lifts the gas discharge tube to where it fires
                            input in1:cc206054dad44be6
```

<!-- berc:generated-end -->
