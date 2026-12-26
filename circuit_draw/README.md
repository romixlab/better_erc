# circuit_draw

The circuit inside a chip as a schematic, for a display list. No UI toolkit and no board is needed.

- `layout` places the circuit: a row for each way between two pins, pull-ups up to the sign of their supply, pull-downs
  and clamps down to that of their ground, and the channels of a repeat drawn once under a header that names them.
  `layout_open` draws every channel of the repeats that it is given, and only the pins and channels that the part has.
  A sign of a supply or a ground comes from the name of a pin and from the circuit, never from the side of a pin.
- `picture` draws it as a layer of [paint_list](../paint_list) in one state: an element is solid while it conducts, has a
  gap while it is open, and is dashed with a question mark where that is not known. A folded
  element whose channels are partly closed and partly open has an unequal sign.
- `words` writes the names, values and conditions as a second layer, with the fonts of the caller.

The ids are those of `PartCircuit::flat()`, so an element of the picture can be found in the conduction graph.
`BLESS=1 cargo test -p circuit_draw --test it` writes the golden pictures in `tests/golden` again.
