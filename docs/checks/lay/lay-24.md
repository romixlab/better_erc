# `LAY-24` Fab notes without stackup, impedance targets or IPC-356 netlist

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on CFG-2 |

<!-- berc:facts-end -->

**Looks at.** The fabrication drawing and outputs.

**What it catches.** A fabrication package without the stackup (layer order, thicknesses, materials), without the controlled-impedance nets and their targets, or without an IPC-D-356 netlist for electrical test.

**Why it matters.** Without a stackup the fab picks its default, which may not give the impedances the design assumed. Without impedance targets per net class the fab does not tune the line widths. Without an IPC-356 netlist the fab's electrical test compares the board against its own Gerbers only, so an inverted inner layer (the files say one thing, the stack was built in another order) or a missing connection that the Gerbers also miss passes test.

**Example.** A 4-layer board with USB (90 Ω differential) and Ethernet (100 Ω differential) ordered with Gerbers only: the fab builds its standard stack, the actual impedance is 110 Ω, and an inner layer swap would go unnoticed at test because there is no netlist to compare against.

**How to check.** Check that the fabrication outputs include a stackup table, an impedance table for the net classes with impedance targets, and an IPC-D-356 file. Whether the notes say enough is a document review; better_erc can list what is missing from the outputs it can see.

**Fix.** Add the stackup and impedance tables to the fab drawing (KiCad can place both as board items), export an IPC-D-356 netlist, and ask the fab to confirm the stack before production.

**References.** IPC-D-356A (bare substrate electrical test data format), by title; KiCad PCB "Fabrication outputs and plotting" and "Configuring board stackup and physical parameters".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
