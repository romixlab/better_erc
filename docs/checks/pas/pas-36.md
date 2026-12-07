# `PAS-36` Common-mode choke wrong for the interface it sits on

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-4, NET-23, NET-24 |

<!-- berc:facts-end -->

**Looks at.** The interface (bus recogniser), the choke's differential and common-mode impedance, cut-off and current rating.

**What it catches.** A common-mode choke on a differential interface whose differential-mode cut-off is below the signal's bandwidth (a CAN or power-line choke on USB 2 high speed), whose leakage inductance distorts the signal, or whose rated current is below the line's (a signal choke on a power pair). USB 3 and PCIe chokes in general are `HS-9`'s.

**Why it matters.** A good signal choke passes the differential signal untouched (flux cancels) and only impedes what is common to both lines. Chokes made for CAN have tens of microhenries common-mode and a leakage (stray) inductance around 0.1 µH (TDK ACT45B) that is fine at 1 Mbit/s and destroys a 480 Mbit/s eye. Chokes for high-speed data list a differential cut-off of GHz.

**Example.** A 51 µH CAN choke reused on a USB 2 port to save a part number: enumeration fails at high speed, full speed works.

**How to check.** For chokes on a recognised bus, compare the choke's differential cut-off (or leakage inductance) with the interface's bandwidth from a table (USB 2 HS, CAN, CAN FD, 100BASE-TX, RS-485) and its current rating with the line's current.

**Fix.** A choke specified for the interface.

**References.** TDK45B; CC1009; CCcmf.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
