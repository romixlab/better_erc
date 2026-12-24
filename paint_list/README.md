# paint_list

A display list for drawings that are looked at while they are panned and zoomed: schematics, diagrams, boards.

- A `Layer` holds items in world units: filled and stroked paths, texts, clips, and placed fragments. A spatial index
  finds the items in view.
- A `Fragment` is drawn once and placed many times with a transform. It can have simpler versions for when it is small.
- A `Typesetter` shapes texts with the fonts it is given, never with those of the system, and keeps what it shaped.
- `Layer::encode` sends what a `View` shows to a `Sink`, in pixels: it leaves out what is outside or too small to read,
  and keeps thin lines visible.

The crate names no renderer, no GPU library and no UI toolkit. `paint_vello` draws a list with Vello, on the GPU and on
the CPU. Licensed MIT OR Apache-2.0.
