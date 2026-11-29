// The better_erc logo: the mark (a check mark drawn as a schematic wire: a junction dot where its two strokes
// meet, a pin's open end at each tip) and the wordmark. The wire is the signal, the dot is the accent.
// render.typ picks a variant and a size; `just logo` exports them all.

#let themes = (
  // ink: the wire, its pin ends and the lettering; signal: the junction dot and the underscore
  light: (ink: rgb("#373c42"), signal: rgb("#0891b2")),
  dark: (ink: rgb("#dddddd"), signal: rgb("#22d3ee")),
  // one colour; `just logo` turns it into currentColor
  mono: (ink: rgb("#000000"), signal: rgb("#000000")),
)
// The icon's tile and the social card are dark, whatever the page around them.
#let tile-fill = rgb("#0f0f10")
#let muted = rgb("#a6a8aa")

// One geometry per size class. The large one is for 48 px and up; the small one sits on a 32 grid, so the strokes
// land on pixels at 16 and 32 px. Points are (x, y), y down: the short stroke's tip, the vertex, the long stroke's
// tip. Both strokes run at 45° so they read as wires KiCad can draw.
#let large = (
  width: 224pt, height: 156pt,
  wire: 20pt, // the wire's width
  a: (30pt, 72pt), v: (88pt, 130pt), b: (194pt, 24pt),
  dot: 25pt, // the junction dot's radius
  pin: 16pt, // a pin end's radius at its stroke's centreline
)
#let small = (
  width: 32pt, height: 32pt,
  wire: 3pt,
  a: (4pt, 17pt), v: (12pt, 25pt), b: (28pt, 9pt),
  dot: 4.5pt,
  pin: none,
)

// The mark alone, tight to its box, transparent around it.
#let mark(theme: "light", geometry: large, ink: auto) = {
  let g = geometry
  let t = themes.at(theme)
  let ink = if ink == auto { t.ink } else { ink }
  block(width: g.width, height: g.height, {
    // A pin end sits on the stroke's far end; the wire stops at its ring, so the ring stays open.
    let toward(p, q, d) = {
      let (dx, dy) = (q.at(0) - p.at(0), q.at(1) - p.at(1))
      let len = calc.sqrt(calc.pow(dx / 1pt, 2) + calc.pow(dy / 1pt, 2)) * 1pt
      (p.at(0) + dx * (d / len), p.at(1) + dy * (d / len))
    }
    let (a, b) = if g.pin == none { (g.a, g.b) } else {
      (toward(g.a, g.v, g.pin), toward(g.b, g.v, g.pin))
    }
    place(top + left, curve(stroke: (paint: ink, thickness: g.wire, cap: "butt", join: "miter"),
      curve.move(a), curve.line(g.v), curve.line(b)))
    if g.pin != none {
      for p in (g.a, g.b) {
        place(top + left, dx: p.at(0) - g.pin, dy: p.at(1) - g.pin,
          circle(radius: g.pin, stroke: (paint: ink, thickness: g.wire * 0.75), fill: none))
      }
    }
    place(top + left, dx: g.v.at(0) - g.dot, dy: g.v.at(1) - g.dot, circle(radius: g.dot, fill: t.signal, stroke: none))
  })
}

// The wordmark: Montserrat SemiBold as in the sibling logos; the underscore is a short wire of the signal colour.
#let font = (font: "Montserrat", weight: "semibold")
#let word-size = 160pt
#let wordmark(theme: "light", ink: auto) = {
  let t = themes.at(theme)
  let ink = if ink == auto { t.ink } else { ink }
  set text(..font, size: word-size, fill: ink, top-edge: "ascender", bottom-edge: "descender")
  let bar-h = 0.1 * word-size
  let bar = box(width: 0.56 * word-size, height: bar-h, baseline: 0.15 * word-size, radius: bar-h / 2, fill: t.signal)
  block([better#h(0.05em)#bar#h(0.05em)erc])
}

// The mark beside the wordmark, its middle on the middle of the lowercase letters.
#let lockup-gap = 64pt
#let mark-scale = 108% // the mark's height against the wordmark's line height
#let horizontal(theme: "light", ink: auto) = context {
  let w = wordmark(theme: theme, ink: ink)
  let ws = measure(w)
  let f = ws.height * mark-scale / large.height
  // x-height of Montserrat is 0.519 em, its ascender 0.968 em: the mark sits on the middle of the x-height
  let mid = 0.968 * word-size - 0.26 * word-size
  let mark-top = mid - large.height * f / 2
  let top-pad = calc.max(0pt, -mark-top)
  block(width: large.width * f + lockup-gap + ws.width, height: calc.max(ws.height, mark-top + large.height * f) + top-pad, {
    place(top + left, dy: mark-top + top-pad, scale(f * 100%, origin: top + left, reflow: true, mark(theme: theme, ink: ink)))
    place(top + left, dx: large.width * f + lockup-gap, dy: top-pad, w)
  })
}

// The mark above the wordmark.
#let stack-gap = 40pt
#let stacked(theme: "light", ink: auto) = context {
  let w = wordmark(theme: theme, ink: ink)
  let ws = measure(w)
  let f = 1.8
  block(width: calc.max(ws.width, large.width * f), height: large.height * f + stack-gap + ws.height, {
    place(top + center, scale(f * 100%, reflow: true, mark(theme: theme, ink: ink)))
    place(bottom + center, w)
  })
}

// The app icon: the dark mark on the dark tile, for avatars, apple-touch and large sizes on any background.
#let icon-size = 512pt
#let icon() = block(width: icon-size, height: icon-size, radius: 22%, fill: tile-fill, clip: true,
  align(center + horizon, scale(icon-size * 0.74 / large.width * 100%, reflow: true, mark(theme: "dark"))))

// The small icon for 16 to 32 px: the small geometry without pin ends, one colour (the light signal, 3.7:1 on white
// and 4.9:1 on dark), no tile, so it reads on light and dark tab bars alike.
#let icon-small() = mark(geometry: small, theme: "light", ink: themes.light.signal)
