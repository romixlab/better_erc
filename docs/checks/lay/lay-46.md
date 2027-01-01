# `LAY-46` Hole does not fit the lead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, IMP-20 |

<!-- berc:facts-end -->

**Looks at.** The plated holes of through-hole parts, the leads of their 3D models or part data, and the thickness of the board.

**What it catches.** A finished hole too tight or too loose for its lead, and a lead too short for the board. It is an error when the lead does not go in, else a warning.

**Why it matters.** A lead that does not fit stops the assembly. One with too little room around it gets no solder up the barrel, and one with too much lets the part stand askew.

**Example.** A terminal block with square pins of 1.3 mm, 1.84 mm across, on holes of 1.5 mm.

**How to check.** Compare the largest width of the lead across its corners with the finished hole. The room around the lead is a setting.

**Fix.** Change the hole in the footprint to the recommended one of the datasheet.

**References.** IPC-2222, *Sectional Design Standard for Rigid Organic Printed Boards*.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
