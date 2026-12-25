# Schematic view: measurements and gaps

What the Sheets page of the app costs in a frame, and what the geometry of a sheet does not say yet.

## Frame times

`cargo run --release -p better_erc_app --example sheet_frames` measures them. The table is for the test schematic `test-4_forty_rails` in a window of 1600 x 1000 points, in milliseconds, median and longest of 60 frames. The PC has no GPU: llvmpipe draws on 10 CPU cores, so the last column is not that of a graphics card.

| Frame | egui | the sheet's layer, CPU part | all, with the copy of the picture back |
|---|---|---|---|
| nothing moves | 0.6, 0.9 | not drawn | 12.1, 15.8 |
| hover | 0.6, 2.7 | not drawn | 12.1, 18.4 |
| zoom | 1.0, 1.3 | 0.5, 2.5 | 14.8, 20.0 |
| pan | 0.7, 1.0 | 0.5, 1.0 | 14.2, 15.5 |

- A pan or a zoom costs 2 to 3 ms more than a frame where nothing moves, also without a GPU.
- A hover does not draw the sheet again.
- Not measured: a real graphics card, and a sheet larger than those of the test schematics.

## Text

Vello draws the texts as glyphs of the app's font, fitted to the box measured for KiCad's font. The picture `sheet_text_sizes` of the tests has one line at 6 to 48 pixels. The line at 8 pixels can be read without effort. The one at 6 pixels is at the limit. A text whose font is below 4 pixels is left out. Up to 12 pixels an upright text stands on a whole pixel row, so its strokes do not blur; a turned text is not hinted.

## What the geometry lacks

- The shapes come as placed, once for each symbol and not once for each library symbol. The view finds those that look alike itself.
- The geometry of a file has one reference for each symbol. A file placed twice gets its references from the parts.
- The items of a bus have no link to the nets in it.
- A pin of a sheet symbol has no UUID, so an editing tool cannot name it.
- The graphic style of a pin, such as inverted or clock, is not read. All pins are plain lines.
- Whether a sheet symbol is not fitted is not in it, so it has no cross.

## Sizes measured from KiCad

They come from `kicad-cli sch export svg` of KiCad 10.0 on `better_erc_app/tests/fixtures/symbol_look.kicad_sch` and sheets like it.

- `_{sub}` and `^{super}` have 0.8 of the text's size. Their baselines are 0.11 of its height lower and 0.29 higher.
- The bar over a name is 1.28 text heights above the baseline. It is 0.1 of a height shorter than the text at each end.
- A dash is 12 line widths long, a dot 1.2, a gap 3, the round ends included.
- A filled arc is the slice to its centre.
- The cross over a part that is not fitted is 3 default lines wide. It goes over the body by 0.6 of the room the pins take beside it.

## What is awkward to click

- A symbol without shapes has no body. The box around its pins and their texts stands for it, when it has two pins or more.
- A wire or a pin takes a click before the part it lies on only within 0.3 mm of its line. Within 4 points it takes one where nothing
  else is. Where a wire lies on a pin, the pin comes first.
- A bus and its labels have no net, so a click there selects only the segment or the label.
- An unfilled graphic takes a click on its lines, a filled one in its whole box.
- A junction and a no-connect flag are known by their place. After a move they are other items.
- A double click is one click for what lies under: only a slower second click goes on to the next item.
- The tree of the sheets does not fold, which makes it long for a design with many sheets.
