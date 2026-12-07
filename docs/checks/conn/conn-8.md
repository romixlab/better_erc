# `CONN-8` MicroHDMI wired with the full size HDMI pinout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Connector type (HDMI type D), nets per pin.

**What it catches.** A micro HDMI (type D) receptacle whose pins carry the signals in the order of the full size type A connector.

**Why it matters.** Both have 19 pins, but in a different order: type A starts with TMDS data 2+ on pin 1 and ends with +5 V on 18 and hot-plug detect on 19; type D starts with hot-plug detect on pin 1 and utility on 2, puts the TMDS pairs with their shields on 3-14, CEC on 15, ground 16, SCL/SDA 17/18 and +5 V on 19. A symbol copied from a type A design, or a type A symbol with a type D footprint, puts +5 V and DDC onto TMDS lanes: no picture, and the 5 V can damage the sink's TMDS inputs.

**Example.** Raspberry Pi 4's micro HDMI connectors J1/J13: pin 1 HPD, 2 UTILITY, 3 D2+, 4 D2 shield, 5 D2−, ..., 19 +5V. The same nets on a type A connector: 1 D2+, 2 D2 shield, 3 D2−, ..., 18 +5V, 19 HPD.

**How to check.** For a connector whose library or footprint says type D, the net on pin 1 and pin 19: HPD-like on 1 and +5 V on 19 is type D; a TMDS net on pin 1 or +5 V on 18 means the type A pinout.

**Fix.** The type D pin table from the connector's datasheet; a library symbol per connector type, not one HDMI symbol for all.

**References.** Wikipedia, HDMI ("Connectors" for types A-E, the infobox for the type A pinout); RPi 4 schematics (micro HDMI J1/J13 pin names).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-8` reports on it.

### `conn-8_micro_hdmi_pinout`

<div class="berc-sheet" markdown>
![The test schematic conn-8_micro_hdmi_pinout](../../assets/schematics/conn-8_micro_hdmi_pinout.svg#only-light){ width="2924" }
![The test schematic conn-8_micro_hdmi_pinout](../../assets/schematics/conn-8_micro_hdmi_pinout-dark.svg#only-dark){ width="2924" }
</div>

```text
  error      CONN-8 #gqv    micro HDMI connector J1 wired with the type A pinout: pin 1 carries /TMDS1_D2+ (a TMDS line; type D has HPD there); pin 18 is on +5V (+5 V of type A; type D has SDA there); pin 19 carries /HPD1 (HPD of type A; type D has +5 V there): +5 V and DDC land on TMDS lanes
                            net +5V, net /HPD1, net /TMDS1_D2+, part J1
                            fix: the type D pin table from the connector's datasheet (1 HPD, 2 utility, 3-14 TMDS, 15 CEC, 16 GND, 17 SCL, 18 SDA, 19 +5 V); a symbol per connector type
  error      CONN-8 #1tp    micro HDMI connector J2 wired with the type A pinout: pin 1 carries /TMDS2_D2+ (a TMDS line; type D has HPD there); pin 18 is on +5V (+5 V of type A; type D has SDA there); pin 19 carries /HPD2 (HPD of type A; type D has +5 V there): +5 V and DDC land on TMDS lanes
                            net +5V, net /HPD2, net /TMDS2_D2+, part J2
                            fix: the type D pin table from the connector's datasheet (1 HPD, 2 utility, 3-14 TMDS, 15 CEC, 16 GND, 17 SCL, 18 SDA, 19 +5 V); a symbol per connector type
```

<!-- berc:generated-end -->
