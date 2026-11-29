# GND checks, explained

Detail page for the `GND` category of the [check catalogue](../checks.md#-gnd---grounds-and-isolation). Each section
explains one check: what it catches, why the board fails without it, a concrete example, what better_erc needs to find
it, the usual fix, and where to read more. The one-line entries in the catalogue stay the source of truth for ID,
severity and wording; this page is the commentary.

References used throughout:

- **MT-031** · Analog Devices, *Grounding Data Converters and Solving the Mystery of "AGND" and "DGND"*, tutorial
  MT-031 (Rev. A, October 2008): ground planes, star ground, separating analog and digital ground planes, AGND and DGND
  pins (fetched through a headless browser, analog.com refuses plain clients).
  [analog.com MT-031.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-031.pdf)
- **SLYT499 / SLYT512** · S. Pithadia, S. More, TI, *Grounding in mixed-signal systems demystified*, Part 1 and Part 2,
  Analog Applications Journal (1Q and 2Q 2013): split vs partitioned planes, signals crossing a split.
  [ti.com/lit/an/slyt499](https://www.ti.com/lit/an/slyt499/slyt499.pdf),
  [ti.com/lit/an/slyt512](https://www.ti.com/lit/an/slyt512/slyt512.pdf)
- **SLLA284** · TI, *Digital Isolator Design Guide*, SLLA284G (July 2022, revised September 2023); §4.3 creepage
  distance, §4.5 reference planes. [ti.com/lit/an/slla284a](https://www.ti.com/lit/an/slla284a/slla284a.pdf)
- **SLLA353** · TI, *Isolation Glossary*, SLLA353A (October 2014, revised September 2017): VIOWM, VIORM, VIOTM, VISO,
  VIOSM, CIO, creepage, CTI. [ti.com/lit/an/slla353](https://www.ti.com/lit/an/slla353/slla353.pdf)
- **SLLA368** · TI, *Low-Emission Designs With ISOW7841 Integrated Signal and Power Isolator*, SLLA368C (May 2017,
  revised February 2019); §4 interlayer side 1-to-side 2 capacitor, §5 direct and capacitive connection to protection
  earth. [ti.com/lit/an/slla368](https://www.ti.com/lit/an/slla368/slla368.pdf)
- **Wikipedia** · [Galvanic isolation](https://en.wikipedia.org/wiki/Galvanic_isolation),
  [Ground loop (electricity)](https://en.wikipedia.org/wiki/Ground_loop_%28electricity%29),
  [Chassis ground](https://en.wikipedia.org/wiki/Chassis_ground).
- **Ott** · H. W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapter 3 (grounding), chapter 17
  (mixed-signal PCB layout).
- **IEC 60384-14** · *Fixed capacitors for use in electronic equipment, Part 14: Sectional specification: Fixed
  capacitors for electromagnetic interference suppression and connection to the supply mains* (X and Y classes); by
  title, not fetched.

## `GND-1` Split grounds without an isolated circuit <a id="gnd-1"></a>

⚠️ warning · needs: ground nets, isolators and isolated converters · [catalogue entry](../checks.md#gnd-1)

**Impl.** mid · depends on NET-5, NET-7

**What it catches.** More than one ground net (`GND`, `AGND`, `PGND`, `GND_ISO`) where no isolator, isolated
converter or transformer separates them: grounds that are split in the schematic for no functional reason.

**Why it matters.** A split ground only makes sense across a real isolation barrier. Without one, the two grounds are
joined somewhere anyway (a 0 Ω, a regulator's pins, the chassis), and every signal that crosses between them returns
through that one joint instead of right under its trace. The loop that forms radiates, picks up noise, and gives
ground offsets in analog measurements: the split makes things worse than one solid plane.

**Example.** B135B (isolated CAN FD to USB) has a real barrier: the PS501 isolated DC/DC makes `+5V0_ISO` for the CAN
side, and the check stays quiet. A sensor board with an `AGND` for its ADC front-end, joined to `GND` only by a 0 Ω at
the regulator while the ADC's SPI lines run from the MCU across the split, is the case it reports.

**How to check.** Ground nets from the power structure (`NET-5`); for each pair, is there a part with a declared
isolation barrier (digital isolator, isolated DC/DC, transformer, optocoupler, `NET-7`) with one side on each? If not,
report the split with the parts that join them.

**Fix.** One ground plane, partitioned by placement (analog parts over the analog area, digital over the digital
area), as MT-031 and SLYT512 recommend; split only across real isolation.

**References.** MT-031 "Ground and power planes", "Separating analog and digital ground planes"; SLYT512 (split vs
partitioned plane, signals crossing a split); Ott chapters 3 and 17.

## `GND-2` Suggest a Y cap between isolated grounds <a id="gnd-2"></a>

💡 suggestion · needs: isolated ground pairs, capacitors between them · [catalogue entry](../checks.md#gnd-2)

**Impl.** mid · depends on NET-5, NET-7

**What it catches.** Two grounds separated by an isolation barrier with no capacitor between them.

**Why it matters.** Isolated DC/DC converters push common-mode current across the barrier through their transformer's
interwinding capacitance at the switching frequency. Without a low-impedance return next to the converter, that current
returns through the cables and the environment: a large antenna, and the usual reason an isolated board fails radiated
emissions. A small safety-rated capacitor across the barrier, or stitching capacitance between planes, closes the loop
locally.

**Example.** B135B has the Y capacitor C508 across its barrier, between the USB side and the isolated CAN side fed by
PS501; the notes from the B135B assembly plan one EMC sample without C508 to measure what it buys. A board with only
the isolators and no capacitor across is the finding.

**How to check.** For each isolated ground pair (`GND-1`), look for a capacitor with one pin on each side; suggest one
if none, and pass it to `GND-6` for its rating.

**Fix.** A Y-rated capacitor (typically hundreds of pF to a few nF), sized for the leakage current the application
allows, or interlayer stitching capacitance in the PCB.

**References.** SLLA368 §4 (side 1-to-side 2 capacitor, stitching capacitance); SLLA353 (CIO); IEC 60384-14 (Y class);
B135 rev C change list (C508).

## `GND-3` Analog and digital grounds joined at more than one point, or not at all <a id="gnd-3"></a>

⚠️ warning · needs: analog and digital ground nets, the parts that join them · [catalogue entry](../checks.md#gnd-3)

**Impl.** easy · depends on NET-5

**What it catches.** A design with separate analog and digital ground nets (`AGND`, `DGND`) that are tied together by
two or more parts (0 Ω, ferrites, net ties, a mixed-signal IC's AGND and DGND pins on different nets), or by none.

**Why it matters.** Split grounds need exactly one joint: with two or more, the plane between the joints carries
digital return current through the analog side, which the split was meant to prevent; with none, the analog side
floats and every signal crossing finds its return through parasitic paths. Both give noise and offsets that move with
digital activity.

**Example.** A board with an ADC that has separate AGND and DGND pins (ADS1256 class), both pins tied at the part as
the datasheet says, plus a 0 Ω `NT1` near the
regulator and a ferrite under the MCU: three joints between `AGND` and `DGND`, three loops.

**How to check.** Parts and net ties with one pin on each of the two ground nets, plus IC pins (AGND/DGND roles) that
join them; exactly one is expected (or zero if the project says the grounds are one plane by naming only).

**Fix.** One joint, usually at the mixed-signal part or the supply entry; or (often better) one plane and no split
(`GND-1`).

**References.** MT-031 "Separating analog and digital ground planes", "Grounding and decoupling mixed-signal ICs
with low digital currents" (AGND and DGND pins joined at the part); SLYT499; SLYT512.

## `GND-4` Net crossing an isolation barrier <a id="gnd-4"></a>

🛑 error · needs: isolator pin sides, the side each net belongs to · [catalogue entry](../checks.md#gnd-4)

**Impl.** mid · depends on NET-7, NET-5

**What it catches.** A net that is on both sides of an isolation barrier: a power symbol or label of one side used on
the other, typically `GND` on a pin of the isolated side, or a non-isolated rail feeding an isolated part.

**Why it matters.** One wrong power symbol bridges the barrier in copper: the isolation is gone, the isolated DC/DC
is shorted across, and the first ground-potential difference in the field (or the hipot test) flows through signal
traces. Netlist-wise it looks perfect, the isolated part is "connected to ground".

**Example.** On an isolated CAN design like B135B, the transceiver's GND pin on the `+5V0_ISO` side given the plain
`GND` power symbol instead of the isolated ground: the CAN ground and the USB ground are now the same net.

**How to check.** From the isolators' pin sides (library, `NET-7`), assign each net to side 1 or side 2 by
propagating through non-isolating parts; a net reached from both sides is the finding, with the path.

**Fix.** Give each side its own ground and rail symbols (`GND_ISO`, `+5V0_ISO`) and recheck every pin of the isolated
parts.

**References.** SLLA284 §4.3 (creepage distance), §4.5 (reference planes); Wikipedia, Galvanic isolation.

## `GND-5` Non-isolated part or structure spanning the barrier <a id="gnd-5"></a>

🛑 error · needs: barrier sides per net, the parts with pins on both sides · [catalogue entry](../checks.md#gnd-5)

**Impl.** mid · depends on NET-7, NET-5

**What it catches.** A part that is not an isolator with pins on both sides of an isolation barrier: a pull-up, a
resistor, a capacitor without a safety rating, a protection diode, a debug header with one ground for both sides, a
shield or mounting hole bonded to both grounds.

**Why it matters.** The barrier is only as good as its weakest link: a 10 kΩ pull-up from the isolated side to the
logic rail leaks current, defeats the common-mode rejection and, at a few hundred volts, burns. A debug header with one
ground pin that both sides use shorts the barrier as soon as a probe is plugged in, and the probe's ground connects
the lab PC to the field side.

**Example.** On B153A the ISOM8600 photo-MOS relay (U101) gives an isolated contact on header pins RL1/RL2; a TVS from
RL1 to the board `GND` "for protection" would put the relay's isolated side back on board ground.

**How to check.** With each net's barrier side from `GND-4`, every part whose pins are on both sides and which is not
an isolator, an isolated converter, a transformer or a Y-rated capacitor (`GND-6`) is a finding.

**Fix.** Keep each passive on one side; protection to the local ground of its side; separate debug grounds or an
isolated debug probe; shields and mounting holes to one ground, decided (`GND-7`).

**References.** SLLA284 §4.3; SLLA353 (creepage, isolation resistance RIO); Wikipedia, Galvanic isolation.

## `GND-6` Isolation rating vs the voltage the barrier must hold <a id="gnd-6"></a>

💡 suggestion · needs: barrier voltage (project), isolation ratings (library) · [catalogue entry](../checks.md#gnd-6)

**Impl.** mid · depends on CFG-2, NET-7

**What it catches.** Isolators, isolated converters, transformers and capacitors across the barrier whose isolation
rating is below what the project needs: working voltage, transient or surge voltage, or a capacitor without a Y
rating.

**Why it matters.** Isolation ratings come in several kinds (VIOWM working, VIORM repetitive peak, VIOTM transient,
VISO one-minute withstand, VIOSM surge) and the weakest part decides. A 1 kV-rated isolated DC/DC next to a 5 kV
digital isolator makes a 1 kV barrier; a plain X7R capacitor across it may meet no isolation spec at all.

**Example.** On B135B the barrier is PS501, the isolated signal path and C508; the weakest of their ratings is the
board's. C508 has to be a Y-rated part: a generic 1 nF 2 kV ceramic of the same size is not safety rated, and when it
fails short it bridges the barrier.

**How to check.** Ratings from the library (`NET-7`), barrier requirement from the project (`CFG-2`); list each part
across the barrier with its rating and the minimum, as a review table.

**Fix.** Parts with matching ratings (and creepage on the layout, `SLLA284` §4.3); Y1 or Y2 class capacitors as the
application's standard asks.

**References.** SLLA353 (VIOWM, VIORM, VIOTM, VISO, VIOSM definitions); SLLA284 §3.1 (parameters of interest), §4.3;
IEC 60384-14.

## `GND-7` Connector shield or case bond not straight on the ground the enclosure asks for <a id="gnd-7"></a>

⚠️ warning · needs: connector shell pins, mounting holes, chassis nets, the project's enclosure · [catalogue entry](../checks.md#gnd-7)

**Impl.** easy · depends on NET-5

**What it catches.** A connector shell, or with a metal case a mounting hole, that does not go straight to the ground
the product's enclosure asks for, and a chassis or earth net joined to no signal ground.

**Why it matters.** A cable shield and a metal case work only when they are bonded with low inductance at the point
where the cable enters. An electrostatic discharge (ESD) on the shell rises in about a nanosecond, and an electrical
fast transient (EFT) burst on the cable carries energy up to about 100 MHz. A resistor, capacitor or ferrite in series
with the shell is a high impedance at those frequencies. The discharge then finds another path, often through the
signal lines and the interface chip. The same impedance lets common-mode noise stay on the shield, and the cable
radiates it. A direct bond at the connector, with several vias, gives those currents a short path to the plane or
the case. A floating chassis net is the worst case: it does not shield and charges up until it arcs.

**The enclosure setting.** Where the shield goes depends on what the product is built into, not on a preference.
The project states it as `grounds.enclosure` in the project file:

| `grounds.enclosure` | Product | Shield and case bonds go |
|---|---|---|
| `none` (default) | plastic case, or no case | straight to `GND` |
| `metal_ground` | metal case bonded to `GND`, with no chassis net of its own | straight to `GND`, mounting holes too |
| `metal_chassis` | metal case on a chassis net | straight to the chassis net, which joins `GND` at one point |

A metal case screwed to the board's ground plane is `metal_ground`: the case is the ground, so the shell and the
mounting holes go straight to `GND`. Mains equipment whose chassis is protective earth is `metal_chassis`: the shell
and the case go to the chassis or `PE` net, and that net joins `GND` once, usually near the connectors. With `none`,
mounting holes are not judged, because a plastic case carries no current.

"Straight" means on the net itself, or joined to it by a net tie, a jumper or a 0 Ω resistor. A resistor, capacitor,
inductor or ferrite between the shell and that ground is a finding. A project that wants such a part for a reason of
its own, such as a measured emissions result, waives the finding and states the reason in the waiver.

**Example.** A USB-C receptacle whose shell pins sit on a net `SHIELD` that reaches `GND` only through 1 MΩ and
4.7 nF, on a board in a plastic case: GND-7 reports that the shell reaches `GND` only through R1 and C2. With the
shell pins on `GND` directly, the default `none` passes it. The same board in an earthed metal case, set to
`metal_chassis`, gets a finding for a shell on `GND` and none for a shell on the chassis net.

**How to check.** better_erc (`erc_checks/src/gnd/gnd_7.rs`) reads the connector shell pins (`SHIELD`, `SH`, `S1`,
`MP`) and the mounting-hole pads that are on a net. For each, it asks whether the net is the wanted ground, is joined
to it by a 0 Ω link, or reaches it only through a resistor, capacitor, inductor or ferrite. A shell that reaches no
ground at all is left to `CONN-16` and `USB-4`. Separately, a net named `CHASSIS`, `SHIELD`, `EARTH` or `PE` that no
part joins to a signal ground is a finding in every enclosure.

With `metal_chassis`, better_erc also counts the bonds between each chassis net and the signal grounds. The parts
across the same two nets form one bond, so a resistor in parallel with a capacitor is one bond, and so is a single net
tie. More than one bond is a finding that names each bond's parts: the chassis then joins `GND` and `AGND` at two
points, and shield currents loop between them. The netlist cannot tell two parts across the same two nets apart by
where they sit, so those always count as one bond.

**Fix.** Put the shield and case bond pins on the wanted net at the connector, with several vias. With a chassis
net, join it to `GND` at one point near the connectors.

**References.** SLLA368 §5 (direct and capacitive connection to protection earth); Ott chapter 3 and §16.2 (shield
termination at the entry); Type-C §3.10.1 (shell and mid-plate to the PCB ground plane, receptacle to chassis);
IEC 61000-4-2 (ESD) and IEC 61000-4-4 (EFT/burst) for the test pulses; Wikipedia, Chassis ground; Wikipedia, Ground
loop (electricity).
