// split_layers — page frame around numbered explanation cards (left, still
// local to this layout until the `list` element lands) and the `layers`
// element (right: a sheet with a stack of toned layers and an optional
// footnote).

#import "../lib/components.typ": *
#import "../elements/layers.typ" as layers-element

#let card-pad = (x: 16, y: 12) // GlassCard's default `px-4 py-3`
#let card-gap = 12.8 // `.split-left-col` gap: 0.8rem
#let connector = (top: 12, left: 23.2, length: 12.8) // `.split-left-connector`

#let pad2(n) = if n < 10 { "0" + str(n) } else { str(n) }

#let left-content(ctx, item, idx, f) = {
  let th = ctx.theme
  let caption = ctx.ty.caption * f
  let step = item.at("step", default: none)
  let marker = step-stamp(
    ctx,
    if has(step) { step } else { pad2(idx + 1) },
    size: 46.4,
    f: f,
    text-size: ctx.ty.caption,
    // `.split-left-step` uses the neutral (primary) tone border outside
    // light-notes; on the glass themes it is a full pill.
    border: if is-terminal(ctx) or is-glass(ctx) { th.tones.neutral.border } else { th.edge },
    tracking: 0.08em,
    // Terminal flattens every radius to 2px; glass uses its 999px pill.
    radius: if is-glass(ctx) { 999 } else if is-terminal(ctx) { 2 } else { 4 },
  )
  let copy = {
    grid(
      columns: (1fr, auto),
      column-gutter: 12 * px * f,
      txt(ctx, "title", ctx.ty.card-title * f, 1.3, item.at("title", default: "")),
      // Baseline-aligned with the title: the smaller line box sits lower.
      pad(top: 4 * px * f, txt(
        ctx,
        "number",
        caption,
        1.5,
        pad2(idx + 1),
        fill: th.muted,
        // Terminal `.split-left-index` tracks at 0.06em.
        tracking: if is-terminal(ctx) { th.tracking.label } else { 0.14em },
      )),
    )
    v(0.32 * rem * f)
    txt(ctx, "body", caption, 1.6, rich(item.at("body", default: "")), fill: th.ink.transparentize(22%))
  }
  let cols = (auto,)
  let cells = (marker,)
  if has(item.at("icon", default: none)) {
    cols.push(auto)
    cells.push(pad(top: 4 * px * f, icon(item.icon, th.primary, ctx.ty.icon-2xl * f)))
  }
  grid(columns: cols + (1fr,), column-gutter: 12 * px * f, ..cells, copy)
}

#let left-card(ctx, item, idx, last, width, extra, f) = {
  let th = ctx.theme
  let inner-w = width - 2 * card-pad.x * px
  let body = {
    left-content(ctx, item, idx, f)
    if not last {
      v(connector.top * px * f)
      // `.split-left-connector`: a primary→glass gradient hairline on the dark
      // glass themes, a flat edge rule elsewhere.
      let conn = if is-glass(ctx) {
        rect(width: 1 * px, height: connector.length * px * f, fill: gradient.linear(
          (th.primary, 0%),
          (th.paper, 100%),
          angle: 90deg,
        ))
      } else { line(angle: 90deg, length: connector.length * px * f, stroke: 1 * px + th.edge) }
      pad(left: connector.left * px * f, conn)
    }
  }
  let height = measure(block(width: inner-w, body)).height + 2 * card-pad.y * px * f + extra
  sheet(ctx, width, height, inset: (x: card-pad.x * px, y: card-pad.y * px * f), radius: if is-terminal(ctx) or is-glass(
    ctx,
  ) {
    ctx.theme.radius.card * px
  } else { 4 * px }, body)
}

#let left-column(ctx, items, width, avail, f) = {
  let gap = card-gap * px * f
  let n = items.len()
  let natural = items.enumerate().map(((i, it)) => measure(left-card(ctx, it, i, i == n - 1, width, 0pt, f)).height)
  let total = natural.sum(default: 0pt) + gap * calc.max(n - 1, 0)
  (total, extra => stack(spacing: gap, ..items.enumerate().map(((i, it)) => left-card(ctx, it, i, i == n - 1, width, extra, f))))
}

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, (width, avail) => {
  let th = ctx.theme
  let items = slide.at("left_items", default: ())
  let items = if items == none { () } else { items }
  let aspect = aspect-of(ctx)
  let (fr, gap) = if aspect == "ratio_48x9" { (4, 1.5) } else if aspect == "ratio_32x9" { (3, 1.35) } else { (1, 1.25) }
  let gap = gap * rem
  let left-w = (width - gap) / (1 + fr)
  let right-w = width - gap - left-w
  let top = 12 * px // `mt-3`
  let height = avail - top
  let right-pad = 16 * px
  let right-inner-w = right-w - 2 * right-pad

  let board = (
    title: slide.at("layers_title", default: none),
    layers: slide.at("layers", default: ()),
    footer: slide.at("footer", default: none),
  )
  let right-h(f) = layers-element.need(ctx, board, right-inner-w, f: f) + 2 * right-pad
  let fits(f) = left-column(ctx, items, left-w, height, f).at(0) <= height and right-h(f) <= height
  let f = fit-factor(fits)
  if f == none {
    f = fit-min
    let need = calc.max(left-column(ctx, items, left-w, height, f).at(0), right-h(f))
    overflow-marker(ctx.index, need, height)
  }
  let (total, build-left) = left-column(ctx, items, left-w, height, f)
  // The column's grid rows stretch: spare height is shared by every card.
  let extra = if items.len() == 0 { 0pt } else { calc.max(0pt, (height - total) / items.len()) }
  v(top)
  grid(
    columns: (left-w, right-w),
    column-gutter: gap,
    block(height: height, clip: true, build-left(extra)),
    sheet(
      ctx,
      right-w,
      height,
      fill: th.sheet,
      inset: (rest: right-pad),
      layers-element.render(ctx, board, right-inner-w, height - 2 * right-pad, f: f),
    ),
  )
})
