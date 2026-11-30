// stat_board — a page whose substance is a handful of striking numbers.
//
// Each tile is a half-width KPI panel: the figure on the left (as large as the
// tile allows), what it measures and where it comes from on the right. Tiles
// stretch to the available height and the board splits into rows, so a numbers
// page fills its canvas instead of leaving a row of cards in the upper half —
// which is why it needs its own layout rather than a paragraph card.
//
//   wide (32:9 / 48:9)   2 columns (3 on 48:9), two rows for four figures
//   16:9                 2 columns

#import "../lib/components.typ": *

#let stat-tile(ctx, stat, width, height, f) = {
  let th = ctx.theme
  let tone = tone-of(ctx, stat.at("tone", default: none), default: "blue")
  let value = str(stat.at("value", default: ""))
  let unit = stat.at("unit", default: none)
  let label = str(stat.at("label", default: ""))
  let note = stat.at("note", default: none)
  let icon-name = stat.at("icon", default: none)
  let pad-x = 22 * px * f
  let pad-y = 16 * px * f
  let inner-w = width - 2 * pad-x
  let inner-h = height - 2 * pad-y
  // The figure takes the left 42% of the panel, capped so a narrow 16:9 tile
  // still leaves room for the label.
  let value-w = calc.min(inner-w * 0.42, 430 * px * f)
  let gap = 22 * px * f
  let text-w = inner-w - value-w - gap
  // A display size derived from the panel height, capped by this page's type
  // scale; the line is then fitted into the value column so "3000 万" and
  // "64.4%" both stay on one line.
  let value-size = calc.min(height * 0.42, ctx.ty.cover-title * 1.35 * f)
  let value-line = fit-height(value-w, value-size * 1.15, g => txt(
    ctx,
    "number",
    value-size * g,
    1.0,
    value,
    fill: tone.text,
  ), max: 1, center: false)
  block(
    width: width,
    height: height,
    fill: th.paper,
    stroke: 1 * px + th.edge,
    radius: th.radius.card * px,
    clip: true,
    {
      // A short tone rule at the top edge keeps the panel from floating.
      place(top + left, rect(width: width, height: 4 * px, fill: tone.solid))
      pad(x: pad-x, y: pad-y, grid(
        columns: (value-w, 1fr),
        column-gutter: gap,
        align: horizon,
        stack(
          spacing: 2 * px * f,
          ..if has(icon-name) { (icon(icon-name, tone.solid, ctx.ty.icon-lg * f),) } else { () },
          block(value-line),
          if has(unit) {
            txt(ctx, "body", ctx.ty.body * f, 1.35, unit, fill: th.muted, tracking: 0.02em)
          } else { [] },
        ),
        stack(
          spacing: 0.6 * rem * f,
          txt(ctx, "body", ctx.ty.body * f, 1.5, label, fill: th.ink),
          ..if has(note) {
            (txt(ctx, "caption", ctx.ty.caption * f, 1.45, note, fill: th.muted),)
          } else { () },
        ),
      ))
    },
  )
}

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), subtitle-gap: 12, gap-after-header: 12, (width, avail) => {
  let stats = slide.at("stats", default: ())
  let stats = if stats == none { () } else { stats }
  if stats.len() == 0 { return }
  let aspect = aspect-of(ctx)
  // 16:9: two columns. 32:9: two, three once the board grows past four figures.
  // 48:9: three.
  let cols = if aspect == "ratio_48x9" {
    calc.min(stats.len(), 3)
  } else if aspect == "ratio_32x9" {
    if stats.len() <= 4 { calc.min(stats.len(), 2) } else { 3 }
  } else {
    calc.min(stats.len(), 2)
  }
  let build(f) = {
    let gap = 18 * px * f
    let rows = calc.ceil(stats.len() / cols)
    let tile-w = (width - gap * (cols - 1)) / cols
    let tile-h = (avail - gap * (rows - 1)) / rows
    let chunks = range(0, stats.len(), step: cols).map(i => stats.slice(i, calc.min(i + cols, stats.len())))
    stack(
      spacing: gap,
      ..chunks.map(chunk => {
        let cells = grid(
          columns: (tile-w,) * chunk.len(),
          column-gutter: gap,
          ..chunk.map(stat => stat-tile(ctx, stat, tile-w, tile-h, f)),
        )
        if chunk.len() < cols {
          pad(left: (width - (tile-w * chunk.len() + gap * (chunk.len() - 1))) / 2, cells)
        } else { cells }
      }),
    )
  }
  // The board is sized by the page, not by its text: a dense board shrinks its
  // tiles, a sparse one keeps the height.
  fit-height(width, avail, build, slide-index: ctx.index, center: true)
})
