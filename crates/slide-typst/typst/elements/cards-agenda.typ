// cards variant: agenda — the numbered agenda grid of `section_intro`: index
// and icon on top, title and body/items below; 16:9 picks its columns per
// count (≤3 one column, 4 two columns, 5 two-on-top + three below, 6 three
// columns), wide pages stack full-width agenda rows.
//
//   el.cards : array of { title, body, items, tone, icon }

#import "../lib/components.typ": *

#let card-index(ctx, tone, idx, size) = txt(
  ctx,
  "number",
  size,
  1.5,
  if idx < 9 { "0" } + str(idx + 1),
  // Terminal forces `.section-intro__card-index` to muted text at 0.06em. The
  // base style (glass themes) is the solid tone with no letter spacing.
  fill: if is-terminal(ctx) { ctx.theme.muted } else { tone.solid },
  tracking: if is-terminal(ctx) { ctx.theme.tracking.label } else if is-glass(ctx) { 0em } else { 0.14em },
)

#let card-text(ctx, card, compact, f) = {
  let ty = ctx.ty
  let th = ctx.theme
  let tone = tone-of(ctx, card.at("tone", default: none))
  let title-size = if compact { ty.body } else { ty.body-strong }
  let text-size = if compact { ty.caption } else { ty.meta }
  let title = txt(ctx, "title", title-size * f, 1.35, card.title)
  let body = if has(card.at("body", default: none)) {
    txt(ctx, "body", text-size * f, if compact { 1.5 } else { 1.7 }, rich(card.body, emphasis: tone.text), fill: th.ink.transparentize(30%))
  } else if has(card.at("items", default: none)) {
    let size = if compact { ty.caption } else { ty.body-tight }
    stack(spacing: 0.5 * rem * f, ..card.items.slice(0, calc.min(2, card.items.len())).map(item => txt(
      ctx,
      "body",
      size * f,
      if compact { 1.5 } else { 1.6 },
      item,
    )))
  }
  (title, body)
}

// Default card: index and icon on top, then title and text.
#let stacked-card(ctx, card, idx, compact, f) = {
  let tone = tone-of(ctx, card.at("tone", default: none))
  let icon-size = (if compact { 2.4 } else { 2.75 }) * rem * f
  let (title, body) = card-text(ctx, card, compact, f)
  stack(
    spacing: (if compact { 0.75 } else { 1 }) * rem * f,
    grid(
      columns: (1fr, icon-size),
      rows: icon-size,
      card-index(ctx, tone, idx, ctx.ty.meta * f),
      icon(card.at("icon", default: "i-carbon:arrow-right"), tone.solid, icon-size),
    ),
    title,
    ..if body != none { (body,) },
  )
}

// Three cards in one column: index | title over text | icon.
#let row-card(ctx, card, idx, f) = {
  let tone = tone-of(ctx, card.at("tone", default: none))
  let icon-size = 2.75 * rem * f
  let (title, body) = card-text(ctx, card, false, f)
  grid(
    columns: (2.25 * rem, 1fr, icon-size),
    column-gutter: 0.75 * rem,
    card-index(ctx, tone, idx, ctx.ty.meta * f),
    stack(spacing: 0.5 * rem * f, title, ..if body != none { (body,) }),
    icon(card.at("icon", default: "i-carbon:arrow-right"), tone.solid, icon-size),
  )
}

// Cell boxes: (card, index, x, y, width, height) in the card area.
#let card-cells(count, cols, width, height, gap) = {
  let rows-of(n, c) = calc.ceil(n / c)
  if cols == none and count == 5 {
    // Two wide cards on top, three below (`span 3` / `span 2` of 6 tracks).
    let row-h = (height - gap) / 2
    let top-w = (width - gap) / 2
    let bottom-w = (width - 2 * gap) / 3
    range(5).map(i => if i < 2 {
      (i * (top-w + gap), 0pt, top-w, row-h)
    } else {
      ((i - 2) * (bottom-w + gap), row-h + gap, bottom-w, row-h)
    })
  } else {
    let cols = if cols != none { cols } else if count <= 3 { 1 } else if count == 6 { 3 } else { 2 }
    let rows = rows-of(count, cols)
    let cell-w = (width - gap * (cols - 1)) / cols
    let cell-h = (height - gap * (rows - 1)) / rows
    range(count).map(i => (
      calc.rem(i, cols) * (cell-w + gap),
      calc.floor(i / cols) * (cell-h + gap),
      cell-w,
      cell-h,
    ))
  }
}

#let card-grid(ctx, cards, width, height, aspect) = {
  let count = cards.len()
  let standard = aspect == "ratio_16x9"
  // Wide pages stack the cards as full-width agenda rows: a grid of tall
  // columns would leave each card mostly empty.
  let rows = if not standard and count > 6 { 2 } else { 1 }
  // Wide pages: full-width agenda rows (one column; two past six cards).
  // 16:9 picks its columns per count in `card-cells`.
  let cols = if not standard {
    if rows == 1 { 1 } else { calc.ceil(count / 2) }
  } else { none }
  let compact = standard and count >= 5
  let gap = (if aspect == "ratio_48x9" { 1.4 } else if aspect == "ratio_32x9" { 1.2 } else { 1 }) * rem
  let pad = (if compact { 1.1 } else { 1.5 }) * rem
  let cells = card-cells(count, cols, width, height, gap)
  let content(card, idx, f) = if standard and count == 3 {
    row-card(ctx, card, idx, f)
  } else if not standard {
    row-card(ctx, card, idx, f)
  } else { stacked-card(ctx, card, idx, compact, f) }

  // One factor for every card keeps the grid visually even.
  let fits(f) = cards
    .enumerate()
    .all(((i, card)) => {
      let (_, _, w, h) = cells.at(i)
      measure(block(width: w - 2 * pad, content(card, i, f))).height <= h - 2 * pad - 3 * px
    })
  let f = fit-factor(fits)
  if f == none {
    let (_, _, w, h) = cells.first()
    overflow-marker(ctx.index, measure(block(width: w - 2 * pad, content(cards.first(), 0, fit-min))).height, h)
    f = fit-min
  }

  block(width: width, height: height, {
    for (i, card) in cards.enumerate() {
      let (x, y, w, h) = cells.at(i)
      let tone = tone-of(ctx, card.at("tone", default: none))
      place(top + left, dx: x, dy: y, block(
        width: w,
        height: h,
        fill: ctx.theme.paper,
        // Terminal and glass cards are plain panels: no 3px tone bar on top.
        stroke: if is-terminal(ctx) or is-glass(ctx) { 1 * px + ctx.theme.edge } else {
          (top: 3 * px + tone.solid, rest: 1 * px + ctx.theme.edge)
        },
        radius: if is-glass(ctx) { ctx.theme.radius.card * px } else { 2 * px },
        inset: pad,
        clip: true,
        // Wide agenda rows centre their single line instead of hugging the top.
        if standard { content(card, i, f) } else { center-v(w - 2 * pad, h - 2 * pad, content(card, i, f)) },
      ))
    }
  })
}

#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let cards = data.at("cards", default: ())
  let cards = if cards == none { () } else { cards }
  if cards.len() == 0 { return }
  card-grid(ctx, cards, width, height, aspect-of(ctx))
}
