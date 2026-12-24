# paint_canvas

An egui widget that shows the layers of a [paint_list](../paint_list) with [Vello](https://github.com/linebender/vello),
on the GPU device eframe already has.

- `install` once, with eframe's render state.
- `Canvas` keeps the camera: pan by drag, zoom to the pointer by wheel or pinch, fit.
- `Sight` is one frame of it: `paint` puts a layer in the picture, and egui can draw between two layers.
  `to_screen` and `to_world` place widgets on the drawing and find what is under the pointer.
- A layer is drawn again only when it is another layer or the camera moved. It asks for no repaint by itself.
