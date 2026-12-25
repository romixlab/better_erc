# circuit_spice

Reads a SPICE netlist as circuits of [circuit_model](../circuit_model): each `.subckt` becomes a circuit, each element
a device with named terminals. Everything it does not understand is named in the notes, with file and line. What is read
and what is not: [docs/circuit-format.md](../docs/circuit-format.md).
