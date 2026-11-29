# Brand assets

The mark is a check mark drawn as a schematic wire. A junction dot sits where its two strokes meet, and each tip ends in a pin's open ring. The wire is drawn at 45°, as KiCad draws a wire.

Source of truth: `logo/logo.typ` (geometry, colours, wordmark) and `logo/render.typ` (one variant per call). `just logo` exports everything below; never edit an export by hand. It needs typst 0.13 or newer, ImageMagick and Montserrat (SIL OFL) installed.

## Files

| File | Use |
|---|---|
| `logo/mark-light.svg`, `mark-dark.svg` | the mark alone, for light and dark pages; book header |
| `logo/mark-mono.svg` | one colour, `currentColor` |
| `logo/better_erc-light.svg`, `-dark.svg`, `-mono.svg` | horizontal lockup; README header |
| `logo/better_erc-stacked-light.svg`, `-dark.svg`, `-mono.svg` | stacked lockup |
| `logo/icon.svg`, `png/icon-180.png`, `png/icon-512.png` | the mark on the dark tile: avatar, apple-touch, app icon |
| `logo/icon-small.svg`, `png/icon-small-16/32/48.png`, `favicon.ico` | 16 to 48 px, one colour, no tile, no pin rings; book favicon |
| `png/better_erc-light-1280.png`, `-dark-1280.png` | the horizontal lockup where SVG is not taken |
| `png/social.png` | 1280 × 640 card: GitHub Settings → Social preview |

The tile icons and the small icon have no light and dark pair: they read on both, checked on white, `#14171f` (book, dark) and `#0d1117` (GitHub, dark).

## Colours

| Role | Light | Dark | Contrast |
|---|---|---|---|
| Signal (junction dot, underscore) | `#0891b2` | `#22d3ee` | 3.7:1 on white; 9.9:1 on `#14171f` |
| Ink (wire, pin rings, lettering) | `#373c42` | `#dddddd` | 11.1:1 on white; 13.2:1 on `#14171f` |
| Accent text in the book | `#0e7490` | `#22d3ee` | 5.4:1 on white; 9.9:1 on `#14171f` |
| Tile, social card | `#0f0f10` | `#0f0f10` | signal 10.6:1, ink 14.1:1 |
| Tagline (social card) | `#a6a8aa` | `#a6a8aa` | 8.0:1 on the tile |

The small icon uses the light signal alone: 3.7:1 on white, 4.9:1 on `#14171f`.

## Clear space and size

- Clear space on every side: the junction dot's diameter.
- Mark: the large drawing from 48 px wide; below that, `icon-small` (drawn on a 32 grid, sharp at 16 and 32 px).
- Horizontal lockup: 120 px wide at least. Stacked: 80 px.

## Do

- Use the light variant on light backgrounds and the dark one on dark; `mono` for one-colour print or embossing.
- Scale the files as they are.

## Do not

- Recolour the dot or the wire, add a gradient, outline or shadow.
- Fill the pin rings: an open ring is a pin's end.
- Put the light variant on a dark page or the reverse.
- Set the wordmark in another font or redraw the underscore as a plain `_`.
- Stretch, rotate or crop the mark.
