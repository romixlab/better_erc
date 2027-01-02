# Adding an interactive check

An interactive check is a page of the website where the reader changes one part of a small circuit and sees what better_erc says about it. [The pull-up of an I2C bus](https://berc.vhrd.tech/try/i2c-pull-up/) is an example. This page explains how such a page is made and how to add one.

The findings on these pages are never typed. The crate `erc_site` changes the KiCad sheet of the demo for every setting of its controls, runs the checker on each result, and records the findings. A page that says something the checker does not say stops the build.

## The files of a demo

A demo is a folder in `website/demos`. Its name is the address of the page: `website/demos/i2c-pull-up` becomes `/try/i2c-pull-up/`.

| File | What it holds |
|---|---|
| `NAME.kicad_sch` | The sheet, with every control at its right option |
| `demo.toml` | The title, the checks, the controls, and what each option changes on the sheet |
| `figure.js` | The picture of each setting, and the words for a setting without a finding |
| `page.html` | The text under the figure |

The website is public. Draw the sheet for the demo, and take nothing from a private design.

## Describing the controls

This `demo.toml` is a short form of the one for the LED resistor:

```toml
title = "How bright is too bright?"
summary = "Pick the resistor of an indicator LED, from none at all to far too much light."
checks = ["DRV-17", "RATE-10", "RATE-7"]

[[control]]
id = "r"
label = "Series resistor"
kind = "range"
start = "none"
good = "4.7k"

[[control.option]]
id = "none"
label = "none"
finds = ["DRV-17"]
sheet = { bridge = ["R1"] }

[[control.option]]
id = "47"
label = "47 Ω"
finds = ["RATE-10"]
sheet = { value = { R1 = "47" } }

[[control.option]]
id = "4.7k"
label = "4.7 kΩ"
```

The `kind` of a control is `range` for a slider, `choice` for a row of buttons, or `switch` for an option that is `on` or `off`. The page opens with the `start` option of each control. The `good` option is one that is right.

`finds` names the checks that report with this option while every other control is at its `good` option. Leave it out where none reports. An `[[expect]]` table states the same for a combination of options:

```toml
[[expect]]
at = { r = "220", v = "12" }
finds = ["RATE-10"]
```

## Changing the sheet

The `sheet` table of an option changes the sheet as you would in the schematic editor:

| Key | What it does |
|---|---|
| `value` | Sets the Value field of parts: `{ R1 = "47" }` |
| `mpn` | Sets the MPN field of parts |
| `remove` | Takes parts away, with the labels and power symbols at their pins |
| `bridge` | Puts a wire in the place of parts with two pins |
| `turn` | Turns parts by 180 degrees |
| `net` | Gives the label or power symbol at a point another name: `{ at = [63.5, 78.74], to = "+12V" }` |

An option can also have a `project` table, which is laid over the project file, and a `state` list, which takes the same values as `berc check --state`.

Each setting is one run of the checker, and the controls multiply. Three controls with ten, four, and three options make 120 runs. A demo may have 2000 settings at most.

To open a setting in KiCad, or to run `berc check` on it, write it to a folder:

```sh
cargo run -p erc_site -- sheet led-resistor r=47 v=12 /tmp/led
```

## Drawing the figure

`figure.js` calls `figure` with the name of the demo and two functions. This one draws a resistor with the chosen value:

```js
figure('led-resistor', {
  draw: (st, say) => new Sch(200, 120).R('R1', st.r, 100, 60, 0).svg('role="img" aria-label="The resistor"'),
  fine: st => `The resistor of ${st.r} is right.`
});
```

`st` holds the option of each control, and `say` holds the findings for this setting. Use `say` to choose the colours, so that the picture and the checker never disagree. `Sch` draws the symbols and wires; its functions are in `website/assets/schem.js`.

The colours are variables in `website/assets/base.css`, one set for the light theme and one for the dark theme. Two of them are red and mean different things. `--accent` is the colour of the brand, and a figure never uses it. `--red` marks a fault, always together with a mark or the number of the check, because some readers do not see the colour.

Everything else belongs to the framework in `website/assets/try.js`. It makes the controls, shows the findings, and keeps the setting in the address of the page. It also measures every text that the page can show and keeps room for the longest one, so nothing moves when a finding changes. Give every setting a picture of the same size for the same reason.

## Writing the page

`page.html` is the text under the figure. A few words in double braces are filled in by the build:

| Slot | What the build writes |
|---|---|
| `{{book I2C-8}}` | The link to the page of a check in the book |
| `{{said I2C-8 r=47k: too weak for 100 kHz}}` | The words, after the build has found them in a finding of this check with this setting |

Controls that a `said` slot does not name are at their `good` option. Use the slot for every quotation. When the words of a finding change, the build stops and names the page.

## Building and checking

`just docs-build` builds the book in `site/book/` and writes the website around it, in `site/`. Until version 0.39.0 the book was in the root of the site, so the build also writes a small page at each of those addresses that leads to the new one and keeps the anchor. `just site-preview OUT` copies the result so that it opens from files, without a server.

```sh
cargo nextest run -p erc_site
just docs-build
just site-preview /tmp/preview
```

The tests compare what `demo.toml` states with the checker, and fill every page. The cards at `/try/`, the link in the atlas, and the link on the page of each check in the book come from `demo.toml`. Run `just book` after you add a demo, because it writes the links into the book.

Look at the new page on a desktop and at the width of a phone, in the light and in the dark theme. Use each control with the keyboard as well.

## The atlas and the front page

The atlas at `/atlas/` lists every check of the [catalogue](checks.md), with a finding from its page in the book. It needs no change when a check is added. A check can also have a small circuit there, in `website/assets/specimens.js`. Where the book's first finding of this check is not the one that the circuit shows, `website/specimens.toml` picks another by a few of its words.

The front page is a demo like the others, in `website/demos/pump-controller`, with the whole report instead of a few checks. The lines between its sections are nets of the demo boards. `website/assets/tracks.js` draws them, and the two figures of the page set their state: a net with a finding on it is dashed and names the check.

The header is the same on the website and in the book. It has one source for each: `website/partials/top.html`, and `docs-overrides/partials/header.html` for the book. A test compares their links.
