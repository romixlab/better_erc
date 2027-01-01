# `LIB-11` Symbol pins mapped to wrong pads on a polarized part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, NET-7 |

**Missing:** transistors, Zeners and diodes with three or more leads without pad names in the part data, LEDs and polarized capacitors on footprints outside KiCad's libraries.

**Data it needs:** graph, part classes, pin roles. **Folds in:** [`BOM-8`](../bom/bom-8.md).

<!-- berc:facts-end -->

**Looks at.** Fitted diodes with one anode and one cathode pin. With a board file: the pad numbers of the placed footprint and the cathode bar on its silkscreen. The package that the footprint's name states. For transistors, diodes, LEDs and shunt references: the pad names in the [part data](../../part-database.md#pin-names-of-the-pads). For diodes, LEDs and polarized capacitors with two pins: the footprint's KiCad library. LEDs and bidirectional TVS diodes are not compared with the silkscreen.

**What it catches.** A diode whose symbol has its anode on the pad at the footprint's cathode bar, one finding per footprint over all its parts. And a Schottky or rectifier diode with cathode 1 and anode 2 in a three-lead package (SOT-23, SOT-23-3, SOT-323), where no diode is connected that way. A transistor, diode or shunt reference whose symbol gives a pad another function than the datasheet does: gate and source changed, or an anode on the unconnected pad. A dual transistor or diode whose symbol draws pins of two devices as one. And a diode, LED or polarized capacitor on a footprint of KiCad's own libraries whose symbol has the other end on pin 1. And a transistor of the other polarity than its symbol: a P-channel MOSFET drawn as an N-channel one, a PNP transistor drawn as an NPN one.

**Why it matters.** The layout matches the schematic, so ERC and DRC pass, yet the part is mounted reversed by design, or the symbol's pin names are swapped and mislead every review that reads them. A reversed TVS or Schottky conducts at power-up. It happens most where pin numbering differs between packages of the same function: diode symbols number cathode 1 in KiCad, but SOT-23 diodes put the cathode or the common pin on pin 3.

**Example.** A BAT54 Schottky in SOT-23 (pin 1 anode, pin 3 cathode) drawn with KiCad's two-pin diode symbol, whose pin 1 is the cathode, on a three-pad SOT-23 footprint: pad 1 gets the cathode net and pad 2 (not connected inside the part) the anode. The diode is out of circuit; in a reverse-polarity protection the board is unprotected. LED orientation at assembly is a related question (`BOM-8`).

**How to check.** Take the silkscreen's reach past each of the two pads. The bar is at the pad where it reaches further by at least `bar_offset` (0.5 mm, a chosen value); a symmetric silkscreen says nothing, unless lines cross the body in one half only, as on an axial diode. A circle or arc round a pad is the outline of a diode that stands upright on it, and does not count. That pad must be the symbol's cathode. In a three-lead package, a single diode uses pad 3, and two in series have the anode on pad 1 and the cathode on pad 2, so cathode 1 with anode 2 is wrong. A Zener is not judged by its package: a shunt reference drawn as one may have that pinout. When the diode with its cathode at the bar blocks from a signal or a rail to ground, as a clamp does, the board is right and only the symbol's pin names are swapped: a warning. On a net below ground (`-12V`, `VEE`) that diode conducts, so it stays an error.

Where the part data names the pads, compare the symbol's pin names with them, pad by pad. A name that tells no gate, drain, source, base, collector, emitter, anode, cathode or reference is not judged. Neither is a pad that is open inside the part, when the symbol repeats on it the name of a pad drawn right. Pins count as changed only when the pad numbers are known to be those of the package: the footprint's name must state a package with one numbering, without a pin order of its own (`SOT-23_GDS`), and on a placed footprint the pads must lie in that order. Of two devices in one package, the pins that share a number in their names (`G1`, `S1`), or else a unit of the symbol, must be one device in the datasheet too.

In KiCad's libraries `Diode_SMD`, `Diode_THT`, `LED_SMD` and `LED_THT`, pad 1 of a two-pad footprint is the cathode. In the `CP_` footprints of the capacitor libraries it is the positive end. An LED that conducts to ground as mounted has only its pin names swapped: a warning.

The polarity of a transistor's symbol is what its name, description and keywords say (`NMOS`, `N-Channel`, `PNP`). It is compared with the `class` in the part data, and a difference is an error. For a part without that, the Value and the Description field of the placed symbol are read, and a difference is a warning, since either side can be the wrong one. A text that names both polarities, as for a complementary pair, is not judged.

**Fix.** Use a symbol whose pin numbering matches the package (a three-pin diode symbol for SOT-23 diodes), or a footprint with the matching pad numbering; keep the pairing in the library part so it is chosen once.

**References.** Diodes Inc., BAT54 datasheet DS11005 Rev. 34-2, page 1 (SOT23 pinout diagram) ([diodes.com](https://www.diodes.com/assets/Datasheets/ds11005.pdf)); Nexperia, BAT54, BAT54A, BAT54C, BAT54S and BAV99 datasheets, table 2 (pinning information); KLC S2.3 (a separate symbol per footprint option), S4.1; KiCad ERC "Assigned footprint doesn't match footprint filters" (catches some mismatches).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-11"]`, or for one run with `--set LIB-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-11.bar_offset` | 0.5 mm | how much further the silkscreen of a diode's footprint reaches past one pad than past the other to count as its cathode bar, or a bar across the body lies from its middle |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-11` reports on it.

### `lib-11_diode_polarity`

<div class="berc-sheet" markdown>
![The test schematic lib-11_diode_polarity](../../assets/schematics/lib-11_diode_polarity.svg#only-light){ width="1401" }
![The test schematic lib-11_diode_polarity](../../assets/schematics/lib-11_diode_polarity-dark.svg#only-dark){ width="1401" }
</div>

```text
  error      LIB-11 #8ez    D12 on footprint Fixture:D_Axial_Bar2: the cathode bar on the silkscreen is at pad 2, which is the anode in the symbol
                            part D12
                            cathode bar = pad 2 (pcb lib-11_diode_polarity.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:6302c58c675e5282
  error      LIB-11 #21t    D2 and D3 on footprint Fixture:D_SOD-523: the cathode bar on the silkscreen is at pad 1, which is the anode in the symbol
                            part D2, part D3
                            cathode bar = pad 1 (pcb lib-11_diode_polarity.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:c6fcd854763c81d5
  error      LIB-11 #zcn    D7 is a diode in a three-lead package with its cathode on pad 1, its anode on pad 2 and nothing on pad 3: no diode of such a package is connected that way
                            part D7
                            related: pin D7.1, pin D7.2
                            fix: use a three-pin symbol with the pinout of the part's datasheet
                            input in1:55480b23c52c62a9
  error      LIB-11 #epr    D9 is a diode in a three-lead package with its cathode on pad 1, its anode on pad 2 and nothing on pad 3: no diode of such a package is connected that way
                            part D9
                            related: pin D9.1, pin D9.2
                            fix: use a three-pin symbol with the pinout of the part's datasheet
                            input in1:8f61d7a2cd72c3ea
```

### `lib-11_swapped_names`

<div class="berc-sheet" markdown>
![The test schematic lib-11_swapped_names](../../assets/schematics/lib-11_swapped_names.svg#only-light){ width="1402" }
![The test schematic lib-11_swapped_names](../../assets/schematics/lib-11_swapped_names-dark.svg#only-dark){ width="1402" }
</div>

```text
  error      LIB-11 #wkc    D3 and D4 on footprint Fixture:D_SOD-523: the cathode bar on the silkscreen is at pad 1, which is the anode in the symbol
                            part D3, part D4
                            cathode bar = pad 1 (pcb lib-11_swapped_names.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:c6fcd854763c81d5
  warning    LIB-11 #e8r    D1 and D2 on footprint Fixture:D_SOD-523: the cathode bar on the silkscreen is at pad 1, which is the anode in the symbol; the part itself blocks to ground, as mounted: the symbol names its pins the wrong way round
                            part D1, part D2
                            cathode bar = pad 1 (pcb lib-11_swapped_names.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:c6fcd854763c81d5
```

### `lib-11_transistor_pads`

<div class="berc-sheet" markdown>
![The test schematic lib-11_transistor_pads](../../assets/schematics/lib-11_transistor_pads.svg#only-light){ width="1850" }
![The test schematic lib-11_transistor_pads](../../assets/schematics/lib-11_transistor_pads-dark.svg#only-dark){ width="1850" }
</div>

```text
  error      LIB-11 #ta3    C1 on footprint Capacitor_SMD:CP_Elec_6.3x7.7: pad 1 of this library is the positive end, and pin 1 of the symbol the negative end
                            part C1
                            fix: use a symbol with the positive end on pin 1, then check the nets on both pins
                            input in1:04a00b86c3915aa7
  error      LIB-11 #aq8    D21 (symbol Fixture:Zener_2Pin): pad 1 is K in the symbol and A in the datasheet; pad 2 is A in the symbol and NC in the datasheet
                            part D21
                            pads = BZX84_SER table 2 p. 2 (partdb builtin:nexperia/bzx84.toml BZX84 (Nexperia))
                            fix: use a symbol with the pinout of the part's datasheet for this package, then check the nets on its pins and route them again
                            input in1:7117ea78c6394ead
  error      LIB-11 #65j    D3 on footprint LED_SMD:LED_0603_1608Metric: pad 1 of this library is the cathode end, and pin 1 of the symbol the anode end
                            part D3
                            fix: use a symbol with the cathode end on pin 1, then check the nets on both pins
                            input in1:cdeb68062476e89a
  error      LIB-11 #7r7    Q1 and Q2 (symbol Fixture:NMOS_SGD): pad 1 is S in the symbol and G in the datasheet; pad 2 is G in the symbol and S in the datasheet
                            part Q1, part Q2
                            pads = VISHAY-71333 p. 1 (partdb builtin:vishay/2n7002k.toml 2N7002K (Vishay))
                            fix: use a symbol with the pinout of the part's datasheet for this package, then check the nets on its pins and route them again
                            input in1:640287869fbe89fa
  error      LIB-11 #tnc    Q5 (symbol Fixture:NMOS_Dual_Crossed): the symbol draws pads 1 (S1), 5 (G2) and 6 (D1) as one part, and the datasheet gives them to two; the symbol draws pads 2 (G1), 3 (D2) and 4 (S2) as one part, and the datasheet gives them to two
                            part Q5
                            pads = NX3020NAKS table 2 (partdb builtin:nexperia/nx3020naks.toml NX3020NAKS)
                            fix: use a symbol with the pinout of the part's datasheet for this package, then check the nets on its pins and route them again
                            input in1:cb6f4b0ea8904272
  warning    LIB-11 #ead    D4 on footprint LED_SMD:LED_0603_1608Metric: pad 1 of this library is the cathode end, and pin 1 of the symbol the anode end; the part itself is connected right, as mounted: the symbol names its pins the wrong way round
                            part D4
                            fix: use a symbol with the cathode end on pin 1, then check the nets on both pins
                            input in1:cdeb68062476e89a
```

### `lib-11_transistor_polarity`

```text
  error      LIB-11 #xnn    Q1 (symbol Fixture:NMOS_GSD): the symbol is an N-channel MOSFET, and the part is a P-channel MOSFET by the datasheet
                            part Q1
                            part = P-channel MOSFET (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: find out which polarity the circuit needs: then change the symbol, or the part and its fields
                            input in1:2b58102e04526fa8
  warning    LIB-11 #rkf    Q2 (symbol Fixture:NPN_BEC): the symbol is an NPN BJT, and the part is a PNP BJT by the Description field
                            part Q2
                            part = PNP BJT (sch lib-11_transistor_polarity.kicad_sch)
                            fix: find out which polarity the circuit needs: then change the symbol, or the part and its fields
                            input in1:50424ece55f97fcf
```

<!-- berc:generated-end -->
