// Element: list — a list of entries. `numbered` renders ruled cards led by a
// stamped step number (or an icon when there is no step), a title over a
// one-line summary; wide pages with four or more entries use two columns.
//
//   el.variant : "numbered" (default) | "bullets" (reserved)
//   el.items   : array of { step, icon, title, body }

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

#let numbered(ctx, items, width, height) = {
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
  fit-page(ctx, width, height, build)
}

// ── bullets ───────────────────────────────────────────────────────────────────
//
// The numbered point column shared by `chart_focus` and `media`: a primary
// index, a card-title line and an optional caption body.

#let bullet-row(ctx, point, index, f) = {
  let th = ctx.theme
  let title = point.at("title", default: "")
  let body = point.at("body", default: none)
  let copy = {
    txt(ctx, "title", ctx.ty.card-title * f, 1.3, title)
    if has(body) and str(body).trim() != "" {
      v(4 * px * f)
      txt(ctx, "body", ctx.ty.caption * f, 1.5, rich(body), fill: th.ink.transparentize(30%))
    }
  }
  let marker = txt(ctx, "number", ctx.ty.card-title * f, 1.3, str(index + 1), fill: th.primary)
  grid(columns: (auto, 1fr), column-gutter: 12 * px * f, marker, copy)
}

// `offset` keeps the index running across the columns of `bullet-columns`: a
// four-point page reads 1 2 | 3 4, not 1 2 | 1 2.
#let bullets(ctx, items, f, offset: 0) = stack(
  spacing: 16 * px * f,
  ..items.enumerate().map(((i, point)) => bullet-row(ctx, point, i + offset, f)),
)

// 文字太多列时（竖图只占很窄一条，文字区会很宽）把要点排成两栏：一栏三十多个字
// 一行读起来比七十个字一行舒服。
#let bullet-columns(ctx, items, f) = {
  let half = calc.ceil(items.len() / 2)
  let left = items.slice(0, half)
  let right = items.slice(half, items.len())
  let gap = 24 * px * f
  grid(
    columns: (1fr, 1fr),
    column-gutter: gap,
    bullets(ctx, left, f),
    if right.len() > 0 { bullets(ctx, right, f, offset: left.len()) } else { none },
  )
}

#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let items = data.at("items", default: ())
  let items = if items == none { () } else { items }
  if items.len() == 0 { return }
  let variant = data.at("variant", default: "numbered")
  if variant == "numbered" {
    numbered(ctx, items, width, height)
  } else if variant == "bullets" {
    fit-height(width, height, f => bullets(ctx, items, f), slide-index: ctx.index, center: true)
  } else {
    none
  }
}
