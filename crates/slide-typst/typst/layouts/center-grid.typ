// center_grid — port of KeynoteCenterGridSlide.vue (+ light-notes memo tiles):
// a centered column — badge, title with an optional accent line, a short rule,
// a grid of toned memo tiles and a footnote — vertically centered on the page.
//
// 16:9 keeps the screen version's `max-w-2xl` (672px) grid cap; wide pages
// split into a hero column (badge/title/accent/footer) and a tile grid.

#import "../lib/components.typ": *

#let item-tone(ctx, item) = tone-of(ctx, item.at("tone", default: none))

#let tile-body(ctx, item, f) = {
  let th = ctx.theme
  align(center, stack(
    spacing: 8 * px * f,
    ..(
      if has(item.at("icon", default: none)) { icon(item.icon, item-tone(ctx, item).solid, ctx.ty.icon-2xl * f) },
      txt(ctx, "title", ctx.ty.card-title * f, 1.3, item.at("title", default: "")),
      if has(item.at("desc", default: none)) {
        txt(ctx, "body", ctx.ty.meta * f, 1.45, item.desc, fill: th.ink.transparentize(40%))
      },
    ).filter(x => x != none),
  ))
}

#let tile-grid(ctx, items, cols, width, f) = {
  let th = ctx.theme
  let gap = 16 * px * f
  let col-w = (width - gap * (cols - 1)) / cols
  let inset = (x: 16 * px * f, top: 17 * px * f, bottom: 16 * px * f) // `p-4` under a 3px top edge
  let rows = range(0, items.len(), step: cols).map(i => items.slice(i, calc.min(i + cols, items.len())))
  stack(spacing: gap, ..rows.map(row => {
    // Grid rows stretch: every tile in a row takes the tallest one's height.
    let height = calc.max(..row.map(item => measure(block(width: col-w - 2 * inset.x, tile-body(ctx, item, f))).height))
    let height = height + inset.top + inset.bottom
    // A short last row stays on the column tracks and is centred under the full
    // rows, so a 4+2 or 4+3 layout does not leave a hole at the right edge.
    // Pad instead of `align(center, …)`: alignment is inherited, so centring the
    // row would also centre the tiles' icon, title and copy.
    let cells = grid(columns: (col-w,) * row.len(), column-gutter: gap, ..row.map(item => sheet(
      ctx,
      col-w,
      height,
      inset: inset,
      // Terminal and glass tiles are plain panels without the 3px tone bar.
      stroke: if is-terminal(ctx) or is-glass(ctx) { 1 * px + th.edge } else {
        (top: 3 * px + item-tone(ctx, item).solid, rest: 1 * px + th.edge)
      },
      ruled: true,
      tile-body(ctx, item, f),
    )))
    if row.len() < cols {
      pad(left: (width - (col-w * row.len() + gap * (row.len() - 1))) / 2, cells)
    } else { cells }
  }))
}

#let column(ctx, slide, width, f) = {
  let th = ctx.theme
  let items = slide.at("center_items", default: ())
  let items = if items == none { () } else { items }
  let badge = slide.at("badge", default: none)
  let accent = slide.at("accent", default: none)
  // `column` only runs on 16:9; wide pages use the hero/tiles split in `render`.
  let cols = calc.max(1, calc.min(4, items.len()))
  let gap = 20 * px * f // `gap-5`

  align(center, tag-pill(ctx, if has(badge) { badge } else { "总结" }, size: ctx.ty.subtitle * f))
  v(gap)
  // Title and accent are separate lines (`<br>`), each wrapped in balance.
  let title-line(value, fill) = align(center, balanced(width, txt(
    ctx,
    "title",
    ctx.ty.title * f,
    1.18,
    value,
    fill: fill,
    tracking: th.tracking.title,
  )))
  title-line(slide.title, th.ink)
  // The screen's `text="var(--primary)"` on the accent span never applies (the
  // attributify value is dropped), so the accent line renders in ink.
  if has(accent) { title-line(accent, if is-terminal(ctx) or is-glass(ctx) { th.ink } else { th.primary }) }
  v(12 * px * f)
  align(center, divider-line(ctx, calc.min(256 * px, width), height: 2 * px, faded: true))
  v(16 * px * f + gap) // `.slide-header` margin-bottom, then the column gap
  if items.len() > 0 {
    let grid-w = calc.min(672 * px, width)
    align(center, block(width: grid-w, tile-grid(ctx, items, cols, grid-w, f)))
  }
  let footer = slide.at("footer", default: none)
  if has(footer) {
    v(gap + 8 * px * f)
    align(center, txt(ctx, "caption", ctx.ty.meta * f, 1.45, rich(footer)))
  }
}

// Hero column of the *16:9* page — kept for the centered composition only;
// wide pages use the shared full-width header instead.
#let hero-column(ctx, slide, width, f) = {
  let th = ctx.theme
  let badge = slide.at("badge", default: none)
  let accent = slide.at("accent", default: none)
  let footer = slide.at("footer", default: none)
  let title-line(value, fill) = txt(
    ctx,
    "title",
    ctx.ty.title * f,
    1.18,
    value,
    fill: fill,
    tracking: th.tracking.title,
  )
  stack(
    spacing: 16 * px * f,
    tag-pill(ctx, if has(badge) { badge } else { "总结" }, size: ctx.ty.subtitle * f),
    title-line(slide.title, th.ink),
    ..if has(accent) {
      (title-line(accent, if is-terminal(ctx) or is-glass(ctx) { th.ink } else { th.primary }),)
    },
    divider-line(ctx, calc.min(200 * px, width), height: 2 * px, faded: true),
    ..if has(footer) {
      (txt(ctx, "caption", ctx.ty.meta * f, 1.45, rich(footer)),)
    },
  )
}

#let render(ctx, slide) = layout(size => {
  let aspect = aspect-of(ctx)
  let items = slide.at("center_items", default: ())
  let items = if items == none { () } else { items }
  if aspect == "ratio_16x9" {
    fit-height(size.width, size.height, f => column(ctx, slide, size.width, f), slide-index: ctx.index, center: true)
  } else {
    // 32:9 / 48:9: a centered memo column leaves two thirds of the canvas
    // empty. Use the shared full-width header band, then lay the tiles out
    // across the whole canvas — four to a row, since the page is twice as wide
    // as it is tall.
    let badge = if has(slide.at("badge", default: none)) { slide.badge } else { "总结" }
    let header = block(width: size.width, wide-header(
      ctx,
      slide,
      size.width,
      badge: badge,
      accent: slide.at("accent", default: none),
    ))
    let head-h = measure(header).height
    let footer = slide.at("footer", default: none)
    let foot = if has(footer) {
      block(width: size.width, align(center, txt(ctx, "caption", ctx.ty.meta, 1.45, rich(footer))))
    } else { none }
    let foot-h = if foot == none { 0pt } else { measure(foot).height + 14 * px }
    let avail = size.height - head-h - foot-h
    // Tiles per row: up to four fit side by side on a 2×/3× canvas; five stay
    // on one line ("five pillars"), six split 3+3 and more go 4+4+…
    let n = items.len()
    let cols = if n <= 4 { calc.max(n, 1) } else if n == 5 { 5 } else if n == 6 { 3 } else { 4 }
    header
    if items.len() > 0 {
      block(
        width: size.width,
        height: avail,
        fit-height(size.width, avail, f => tile-grid(ctx, items, cols, size.width, f), slide-index: ctx.index, center: true, max: wide-fit-max),
      )
    }
    if foot != none {
      v(14 * px)
      foot
    }
  }
})
