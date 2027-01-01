# `DRV-24` Motor energy with no way out of the supply

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** The supply of each bridge that drives a motor or a coil both ways, or that leads to a connector: two transistors between the supply and ground, or an IC that its symbol describes as a motor driver or a bridge, but not as a converter, a regulator or an amplifier.

**What it catches.** A supply that takes no energy back. All its sources sit behind a diode, an ideal diode or a converter, and nothing on it takes the energy: no TVS or zener to ground, and no brake resistor with a transistor.

**Why it matters.** A motor that is braked is a generator, and the bridge works as a step-up converter that returns the energy of the turning mass to the supply. A battery or a supply on the same net takes it. Behind a diode only the capacitors can, and their voltage rises until the energy is stored: V = √(V₀² + 2E/C). The transistors of the bridge and every other part on the supply see that voltage.

**Example.** A 24 V motor bridge behind a reverse-polarity diode has 1000 µF. When the motor is stopped quickly, 2 J come back. They charge the capacitor to 68 V, and the 55 V transistors break down.

**How to check.** The way goes from the bridge back to its sources, through fuses, ferrites, inductors, and resistors up to 1 Ω. A connector, a battery or a load switch on the supply ends it: the energy may leave there, and nothing is reported. A clamp on the supply, or a resistor of up to `chopper_ohms` (100 Ω, a chosen value) that a transistor switches to ground, ends it too. Whether either is strong enough is not checked.

The energy is not in the schematic, so without more data each such supply is a candidate. State it in the project file as `braking_energy` of the supply's net, in joules: ½·J·ω² of everything that turns, or ½·L·I² of a coil. The check then compares the voltage that the capacitors reach with the lowest absolute maximum of the ICs on the supply and the transistors of the bridge. Behind diodes a higher voltage is a warning. Behind a converter it stays a candidate, because some converters take current back. A lower voltage is not reported.

**Fix.** A brake resistor that a transistor switches on above the supply voltage, a TVS that is rated for the energy, more bulk capacitance, or a supply that takes current back.

**References.** KiCad Schematic Review, motor control checklist ("Regeneration/braking energy must have a path: bus capacitance, brake chopper, supply absorption, or explicit overvoltage shutdown").

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
