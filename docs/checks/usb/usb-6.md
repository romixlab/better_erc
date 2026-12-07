# `USB-6` USB host port with less than 120 µF bulk on VBUS

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, IMP-6 |

<!-- berc:facts-end -->

**Looks at.** Port role, capacitors on VBUS.

**What it catches.** A host or hub downstream-facing port that supplies VBUS with less than 120 µF of low-ESR capacitance behind its power switch.

**Why it matters.** The 120 µF is the other half of the inrush budget of `USB-5`: when a device with its allowed 10 µF is attached, the charge comes from the host's bulk and the droop stays under 330 mV. With only a few µF the port voltage collapses on every attach, the devices already on that supply brown out, and the port switch may read the attach as a short and latch off.

**Example.** A carrier board whose downstream Type-A port is fed from the 5 V rail through a TPS2051-class switch with 10 µF after it: plugging in a USB stick with 10 µF dips VBUS by more than a volt, and the hub on the same rail drops its other devices.

**How to check.** Ports that source VBUS (Rp on CC, a Type-A receptacle, a power switch from a rail to VBUS, or the project says host); sum the capacitance on VBUS behind the switch; compare with 120 µF per hub (per port group sharing one supply).

**Fix.** 120 µF of low-ESR bulk (polymer, or ceramics with derating counted, `RPT-1`) close to the connectors. Type-C sources follow AN5225's values for the connector side, with the bulk behind the switch.

**References.** USB 2.0 §7.2.4.1 (CHPB no less than 120 µF per hub); AN5225 §14.3.2 (source mode capacitors).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
