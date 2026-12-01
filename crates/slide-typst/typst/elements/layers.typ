// Element: layers — a stack of toned layer rows (bottom = most concrete)
// separated by faint arrows, with an optional title and footnote.
//
// On 16:9 the rows hug their natural height; on 32:9 / 48:9 the stack becomes a
// full-height ladder, every row taking an equal share of the sheet.
//
//   el.title  : optional heading (defaults to "架构层次")
//   el.layers : array of { title, meta, tone }
//   el.footer : optional footnote inside the sheet
//
// `f` is the page fit factor supplied by the frame during the transition to
// slot-level fitting.

#import "../lib/components.typ": *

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

#let natural-content(ctx, el, f) = {
  let th = ctx.theme
  let layers = el.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = el.at("title", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let arrow-s = ctx.ty.icon-xl * 0.75 * f
  let arrow(next) = block(width: 100%, height: arrow-h, inset: (top: (arrow-h - arrow-s) / 2), align(center, icon(
    "i-carbon:arrow-up",
    next.text.transparentize(70%),
    arrow-s,
  )))
  let footer = el.at("footer", default: none)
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
#let spread-content(ctx, el, f, height, width) = {
  let layers = el.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = el.at("title", default: none)
  let footer = el.at("footer", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let arrow-s = ctx.ty.icon-xl * 0.75 * f
  let title-h = measure(block(width: width, txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) {
    title
  } else { "架构层次" }))).height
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
        if next != none {
          block(width: 100%, height: arrow-h, inset: (top: (arrow-h - arrow-s) / 2), align(center, icon(
            "i-carbon:arrow-up",
            next.text.transparentize(70%),
            arrow-s,
          )))
        },
      )
    }).flatten(),
    ..if has(footer) {
      (block(width: 100%, height: footer-h, align(center + horizon, txt(
        ctx,
        "caption",
        ctx.ty.caption * f,
        1.5,
        rich(footer),
      ))),)
    },
  )
}

// Height the spread stack truly needs at factor `f`, in the same geometry
// `spread-content` renders: title, equal rows floored at 48px (each at least
// its content plus the row inset), arrows and footer. Measuring the natural
// content instead would accept factors whose spread rows overflow the sheet
// and get clipped silently.
#let spread-need(ctx, el, f, width) = {
  let layers = el.at("layers", default: ())
  let layers = if layers == none { () } else { layers }
  let title = el.at("title", default: none)
  let footer = el.at("footer", default: none)
  let arrow-h = ctx.ty.icon-xl * 1.5 * f
  let title-h = measure(block(width: width, txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) {
    title
  } else { "架构层次" }))).height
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

#let spread(ctx) = aspect-of(ctx) != "ratio_16x9"

/// Natural height of the sheet content (before the sheet's own padding).
#let need(ctx, el, width, f: 1) = {
  if spread(ctx) {
    spread-need(ctx, el, f, width)
  } else {
    measure(block(width: width, natural-content(ctx, el, f))).height
  }
}

/// Draw into the sheet's inner content area.
#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  if spread(ctx) {
    spread-content(ctx, data, f, height, width)
  } else {
    natural-content(ctx, data, f)
  }
}
