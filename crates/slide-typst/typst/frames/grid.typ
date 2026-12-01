// Frame: grid — equal cells, one element per cell (four KPI tiles, two charts
// side by side, a gallery of small cards).

#import "../lib/components.typ": *
#import "../lib/elements.typ" as element

#let slot-elements(slide) = {
  let elements = slide.at("elements", default: ())
  let cells = elements.filter(e => e.at("slot", default: "cell") == "cell")
  if cells.len() > 0 { cells } else { elements }
}

#let columns-for(n, aspect) = {
  if aspect == "ratio_16x9" {
    if n <= 2 { n } else if n <= 4 { 2 } else { 3 }
  } else if aspect == "ratio_48x9" {
    calc.min(4, n)
  } else {
    calc.min(3, n)
  }
}

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  (width, height) => {
    let elements = slot-elements(slide)
    if elements.len() == 0 { return }
    let cols = calc.max(1, columns-for(elements.len(), aspect-of(ctx)))
    let rows = calc.ceil(elements.len() / cols)
    let gap = 14 * px
    let cell-w = (width - gap * (cols - 1)) / cols
    let cell-h = (height - gap * (rows - 1)) / rows
    let chunks = range(0, elements.len(), step: cols).map(i => elements.slice(i, calc.min(i + cols, elements.len())))
    stack(
      spacing: gap,
      ..chunks.map(chunk => grid(
        columns: (cell-w,) * chunk.len(),
        column-gutter: gap,
        ..chunk.map(e => element.render(ctx, e, cell-w, cell-h)),
      )),
    )
  },
)
