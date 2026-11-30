// section_list — port of KeynoteSectionListSlide.vue (+ light-notes lined notes):
// a vertical list of ruled cards, each led by a stamped step number (or an
// icon when there is no step), with a title over a one-line summary.

#import "../lib/components.typ": *

#let card-pad = (left: 23, right: 20, y: 16) // `px-5 py-4` inside the 3px left edge

#let item-body(ctx, item, f) = {
  let th = ctx.theme
  let glass = is-glass(ctx)
  let marker = if has(item.at("step", default: none)) {
    // StepNumber: a full 999px pill on the glass themes, its digit in
    // `--primary-light`.
    step-stamp(ctx, item.step, f: f, radius: if glass { 999 } else { 3 }, digit: if glass {
      th.primary-strong
    } else { auto })
  } else if has(item.at("icon", default: none)) {
    pad(top: 4 * px * f, icon(item.icon, th.primary, ctx.ty.icon-2xl * f))
  }
  let copy = {
    txt(ctx, "title", ctx.ty.card-title * f, 1.3, item.at("title", default: ""))
    v(4 * px * f)
    txt(ctx, "body", ctx.ty.meta * f, 1.5, rich(item.at("body", default: "")), fill: th.ink.transparentize(30%))
  }
  if marker == none { copy } else { grid(columns: (auto, 1fr), column-gutter: 16 * px * f, marker, copy) }
}

// `height` lets a two-column row give every card the taller one's height,
// like CSS grid rows stretching.
#let item-card(ctx, item, width, f, height: auto) = {
  let inset = (left: card-pad.left * px, right: card-pad.right * px, y: card-pad.y * px * f)
  let body = item-body(ctx, item, f)
  let height = if height == auto {
    measure(block(width: width - inset.left - inset.right, body)).height + 2 * inset.y
  } else { height }
  sheet(
    ctx,
    width,
    height,
    inset: inset,
    // `.section-list-card` is a plain glass panel on the dark glass themes;
    // light-notes keeps the inset 3px left edge, terminal its 1px frame.
    stroke: if is-glass(ctx) { 1 * px + ctx.theme.edge } else {
      (left: 3 * px + ctx.theme.edge, rest: 1 * px + ctx.theme.edge)
    },
    ruled: true,
    body,
  )
}

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, (width, avail) => {
  let items = slide.at("list_items", default: ())
  let items = if items == none { () } else { items }
  if items.len() == 0 { return }
  // Wide pages: four or more entries read as two columns; full-width rows
  // would stretch one short sentence across the whole body.
  let two-col = aspect-of(ctx) != "ratio_16x9" and items.len() >= 4
  let build(f) = {
    v(12 * px * f) // `mt-3`, inside the centered block as in the template
    if not two-col {
      stack(spacing: 16 * px * f, ..items.map(item => item-card(ctx, item, width, f)))
    } else {
      let gap = 16 * px * f
      let col-w = (width - gap) / 2
      let chunks = range(0, items.len(), step: 2).map(i => items.slice(i, calc.min(i + 2, items.len())))
      stack(spacing: gap, ..chunks.map(chunk => {
        let row-h = calc.max(..chunk.map(it => measure(block(width: col-w, item-card(ctx, it, col-w, f))).height))
        grid(columns: (col-w,) * chunk.len(), column-gutter: gap, ..chunk.map(it => item-card(ctx, it, col-w, f, height: row-h)))
      }))
    }
  }
  fit-height(width, avail, build, slide-index: ctx.index, center: true)
})
