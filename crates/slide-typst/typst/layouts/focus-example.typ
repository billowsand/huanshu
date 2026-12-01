// focus_example — page frame around ruled point cards (left) and the
// `example` element (right: annotated example sheet with a ranked list).
//
// The point cards are still local to this layout until the `list` element
// lands; the example sheet already renders through its element.

#import "../lib/components.typ": *
#import "../elements/example.typ" as example-element

#let gap = 20 // `gap-5` between the columns

#let point-card(ctx, point, width, f) = {
  let th = ctx.theme
  let inset = (left: 19 * px, right: 16 * px, y: 12 * px * f) // `px-4 py-3` + 3px edge
  let copy = {
    txt(ctx, "title", ctx.ty.card-title * f, 1.3, point.at("title", default: ""))
    if has(point.at("body", default: none)) {
      v(4 * px * f)
      txt(ctx, "body", ctx.ty.caption * f, 1.5, rich(point.body), fill: th.ink.transparentize(30%))
    }
  }
  let body = if has(point.at("icon", default: none)) {
    grid(
      columns: (auto, 1fr),
      column-gutter: 12 * px * f,
      pad(top: 4 * px * f, icon(point.icon, th.primary, ctx.ty.icon-2xl * f)),
      copy,
    )
  } else { copy }
  let height = measure(block(width: width - inset.left - inset.right, body)).height + 2 * inset.y
  // Terminal and glass `.focus-point`: uniform 1px border, no 3px left accent.
  let stroke = if is-terminal(ctx) or is-glass(ctx) { 1 * px + th.edge } else {
    (left: 3 * px + th.edge, rest: 1 * px + th.edge)
  }
  sheet(ctx, width, height, inset: inset, stroke: stroke, ruled: true, body)
}

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, (width, avail) => {
  let points = slide.at("points", default: ())
  let points = if points == none { () } else { points }
  let col-w = (width - gap * px) / 2

  let example = (
    title: slide.at("example_title", default: none),
    body: slide.at("example_body", default: none),
    ranking_title: slide.at("ranking_title", default: none),
    ranking: slide.at("ranking", default: ()),
  )

  let build(f) = {
    let left = stack(spacing: 12 * px * f, ..points.map(p => point-card(ctx, p, col-w, f)))
    let left-h = measure(block(width: col-w, left)).height
    let ex-h = example-element.natural-height(ctx, example, col-w, f: f)
    // Grid rows stretch: the example sheet is at least as tall as the points.
    let height = calc.max(left-h, ex-h)
    v(16 * px * f) // `mt-4`
    grid(
      columns: (col-w, col-w),
      column-gutter: gap * px,
      left,
      example-element.render(ctx, example, col-w, height, f: f),
    )
  }
  fit-page(ctx, width, avail, build)
})
