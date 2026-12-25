# circuit_tape

Circuits of [circuit_model](../circuit_model) in a `ww_tape` file. Every object lies under a key of its own, an edit
appends only what it changed, and the file carries the description of its types. Works on bytes, so it runs where there
is no file system. The format is described in [docs/circuit-format.md](../docs/circuit-format.md).
