// split_layers — port of KeynoteSplitLayersSlide.vue (+ light-notes labeled
// sheets): numbered explanation cards on the left, joined by fine ink lines;
// on the right a sheet with a stack of toned layers (bottom = most concrete)
// separated by faint arrows, and an optional footnote.

#import "../lib/components.typ": *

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

// The title / meta line. `avail` is the inner width of the row.
#let layer-line(ctx, layer, f, avail) = {
  let th = ctx.theme
  let size = ctx.ty.caption * f
  let title = txt(ctx, "body", size, 1.5, layer.at("title", default: ""))
  let meta = txt(ctx, "caption", size, 1.5, str(layer.at("meta", default: "")), fill: th.muted)
  let gap = 12 * px * f
  let avail = avail - gap
  // `flex justify-between`: both spans keep their natural width when they
  // fit; otherwise both shrink in proportion to it (`flex-shrink: 1`).
  // A `(1fr, auto)` grid would hand a long meta its full width and squeeze
  // the title to one character per line. The title keeps at least a
  // quarter of the row so a very long meta cannot crush it either.
  let (tw, mw) = (measure(title).width, measure(meta).width)
  let title-w = if tw + mw <= avail { tw } else {
    calc.max(tw * (avail / (tw + mw)), calc.min(tw, avail * 0.25))
  }
  // A wrapped title is balanced (no lone last character); the width that
  // frees up goes to the meta. The meta box sits at the right edge, its
  // own lines left-aligned.
  let title-box = balanced(title-w, title)
  let title-w = measure(title-box).width
  let meta-w = calc.min(mw, avail - title-w)
  grid(
    columns: (title-w, 1fr),
    column-gutter: gap,
    align: (left + horizon, right + horizon),
    title-box,
    block(width: meta-w, {
      set align(left)
      meta
    }),
  )
}

#let layer-row(ctx, layer, f, height: auto, width: none) = {
  let th = ctx.theme
  let tone = tone-of(ctx, layer.at("tone", default: none))
  let inset-x = 14 * px + 12 * px
  let inset-y = 8 * px * f
  // light-notes: paper with an inset 3px tone bar; terminal and glass: a
  // tone-tinted row with a uniform 1px tone border (rounded 8px on glass,
  // the template's `rounded-lg`).
  let frame = (
    fill: if is-terminal(ctx) or is-glass(ctx) { tone.bg } else { th.paper },
    stroke: if is-terminal(ctx) or is-glass(ctx) { 1 * px + tone.border } else {
      (left: 3 * px + tone.solid, rest: 1 * px + tone.border)
    },
    radius: if is-glass(ctx) { 8 * px } else { 2 * px },
    inset: (left: 14 * px, right: 12 * px, y: inset-y),
  )
  if width != none {
    // Stretched row (wide pages): the card fills the band and its line is
    // centred vertically.
    block(
      width: width,
      height: height,
      ..frame,
      center-v(width - inset-x, height - 2 * inset-y, layer-line(ctx, layer, f, width - inset-x)),
    )
  } else {
    block(
      width: 100%,
      height: height,
      ..frame,
      layout(region => layer-line(ctx, layer, f, region.width)),
    )
  }
}

#let right-content(ctx, slide, f) = {
  let th = ctx.theme
  let layers = slide.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = slide.at("layers_title", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let arrow-s = ctx.ty.icon-xl * 0.75 * f
  let arrow(next) = block(width: 100%, height: arrow-h, inset: (top: (arrow-h - arrow-s) / 2), align(center, icon(
    "i-carbon:arrow-up",
    next.text.transparentize(70%),
    arrow-s,
  )))
  let footer = slide.at("footer", default: none)
  txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) { title } else { "架构层次" })
  v(16 * px * f) // `mb-1` + `gap-3`
  for (i, layer) in layers.enumerate() {
    layer-row(ctx, layer, f)
    if i < layers.len() - 1 {
      let next = tone-of(ctx, layers.at(i + 1).at("tone", default: none))
      v(8 * px * f)
      arrow(next)
      v(8 * px * f)
    }
  }
  if has(footer) {
    v(16 * px * f) // `mt-1` + `gap-3`
    align(center, txt(ctx, "caption", ctx.ty.caption * f, 1.5, rich(footer)))
  }
}

// Wide pages: the layer stack becomes a full-height ladder — every layer gets
// an equal share of the sheet instead of hugging the top.
#let right-content-spread(ctx, slide, f, height, width) = {
  let th = ctx.theme
  let layers = slide.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = slide.at("layers_title", default: none)
  let footer = slide.at("footer", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let arrow-s = ctx.ty.icon-xl * 0.75 * f
  let title-h = measure(block(width: width, txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) { title } else { "架构层次" }))).height
  let footer-h = if has(footer) {
    measure(block(width: width, txt(ctx, "caption", ctx.ty.caption * f, 1.5, rich(footer)))).height + 8 * px
  } else { 0pt }
  let arrows = calc.max(layers.len() - 1, 0) * (arrow-h + 16 * px)
  let n = calc.max(layers.len(), 1)
  let row-h = calc.max(48 * px, (height - title-h - footer-h - arrows) / n)
  stack(
    spacing: 0pt,
    txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) { title } else { "架构层次" }),
    ..layers.enumerate().map(((i, layer)) => {
      let next = if i < layers.len() - 1 {
        tone-of(ctx, layers.at(i + 1).at("tone", default: none))
      } else { none }
      (
        layer-row(ctx, layer, f, height: row-h, width: width),
        if next != none { block(width: 100%, height: arrow-h, inset: (top: (arrow-h - arrow-s) / 2), align(center, icon("i-carbon:arrow-up", next.text.transparentize(70%), arrow-s))) },
      )
    }).flatten(),
    ..if has(footer) { (block(width: 100%, height: footer-h, align(center + horizon, txt(ctx, "caption", ctx.ty.caption * f, 1.5, rich(footer)))),) },
  )
}

// Height the spread stack truly needs at factor `f`, in the same geometry
// `right-content-spread` renders: title, equal rows floored at 48px (each at
// least its content plus the row inset), arrows and footer. Measuring the
// natural `right-content` instead would accept factors whose spread rows
// overflow the sheet and get clipped silently.
#let spread-need(ctx, slide, f, width) = {
  let layers = slide.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = slide.at("layers_title", default: none)
  let footer = slide.at("footer", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let title-h = measure(block(width: width, txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) { title } else { "架构层次" }))).height
  let footer-h = if has(footer) {
    measure(block(width: width, txt(ctx, "caption", ctx.ty.caption * f, 1.5, rich(footer)))).height + 8 * px
  } else { 0pt }
  let arrows = calc.max(layers.len() - 1, 0) * (arrow-h + 16 * px)
  let inset-x = 14 * px + 12 * px
  let row-need = calc.max(48 * px, ..layers.map(l => measure(block(
    width: width - inset-x,
    layer-line(ctx, l, f, width - inset-x),
  )).height + 2 * 8 * px * f))
  title-h + footer-h + arrows + calc.max(layers.len(), 1) * row-need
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
  let spread = aspect != "ratio_16x9"
  let right-h(f) = if spread {
    spread-need(ctx, slide, f, right-w - 2 * right-pad) + 2 * right-pad
  } else {
    measure(block(width: right-w - 2 * right-pad, right-content(ctx, slide, f))).height + 2 * right-pad
  }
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
      if spread {
        right-content-spread(ctx, slide, f, height - 2 * right-pad, right-w - 2 * right-pad)
      } else {
        right-content(ctx, slide, f)
      },
    ),
  )
})
