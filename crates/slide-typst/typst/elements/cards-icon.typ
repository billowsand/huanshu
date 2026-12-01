// cards variant: icon — the icon tiles of `center_grid`: a centered tile grid
// with an icon, title and one-line description per tile. Rows stretch to the
// tallest tile in the row.
//
//   el.cards : array of { title, desc, icon, tone }
//
// The layout owns the badge / headline / footer and calls this element with
// the page fit factor `f`; height is unused because the tiles size to content.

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

#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let items = data.at("cards", default: ())
  let items = if items == none { () } else { items }
  if items.len() == 0 { return }
  let n = items.len()
  let aspect = aspect-of(ctx)
  // 16:9 keeps the screen version's `max-w-2xl` grid cap at the call site;
  // wide pages fit up to five pillars on one line, six as 3+3, more as 4+4+…
  let cols = if aspect == "ratio_16x9" {
    calc.max(1, calc.min(4, n))
  } else if n <= 4 {
    calc.max(n, 1)
  } else if n == 5 { 5 } else if n == 6 { 3 } else { 4 }
  tile-grid(ctx, items, cols, width, f)
}
