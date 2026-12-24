# paint_vello

Draws the layers of a `paint_list` with [Vello](https://github.com/linebender/vello), behind one trait, `Backend`:

| Backend | Feature | Draws into |
|---|---|---|
| `Gpu` | `gpu` | a wgpu texture, for the screen (vello_gpu) |
| `Cpu` | `cpu` | pixels in memory, for pictures and tests on a PC without a GPU (vello_cpu) |

Both turn paths into the same strips, so a picture from the CPU shows what the screen shows. Neither is on by default.
Licensed MIT OR Apache-2.0.
