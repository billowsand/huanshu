// Element: table — a data table card: title, GFM-derived header/rows, source
// caption. The data comes from a ```table```-free Markdown pipe table parsed by
// `input.rs`; the LLM only writes the interpretation points beside it, so this
// element never trusts model output for the grid itself.
//
//   el.table : TableSpec (title, columns, rows, align, source_note)
//
// Cells are plain text (routed through `rich()` by `txt`), never Typst markup.
// A table that cannot be laid out (missing columns/rows) shows a placeholder
// instead of failing the compile: one bad table must not fail the whole export
// or the thumbnail batch.

#import "../lib/components.typ": *
#import "../lib/media.typ" as media-lib
#import "../lib/chart.typ": as-text

// Shown when the element has no table or the data is structurally unusable.
#let placeholder(ctx, w, h, label, detail: none) = media-lib.placeholder(
  ctx,
  w,
  h,
  label,
  detail: detail,
  icon-name: "i-carbon:table",
  icon-ratio: 0.3,
  radius: ctx.theme.radius.card * px,
)

// `figcaption` under the grid. Tables parsed from the document have no explicit
// source, so they read "文档" like a chart sourced from user input.
#let source-caption(ctx, table, f, truncated: none) = {
  let th = ctx.theme
  let note = table.at("source_note", default: none)
  let base = if note != none and as-text(note).trim() != "" {
    "数据来源：" + as-text(note).trim()
  } else {
    "数据来源：文档"
  }
  let text = if truncated != none { base + " · " + truncated } else { base }
  let ink = if ctx.theme.family == "notes" { th.ink } else { th.muted }
  txt(ctx, "caption", ctx.ty.caption * f, 1.5, text, fill: ink)
}

#let alignment(value) = if value == "center" { center } else if value == "right" { right } else { left }

// A single data row is capped so a 30-row Markdown table still reads on a
// slide. The document keeps the full table; the caption says how many rows
// were left out.
#let max-rows = 12

#let table-body(ctx, columns, rows, aligns, f) = {
  let th = ctx.theme
  let n = columns.len()
  let aligns = range(n).map(i => alignment(if i < aligns.len() { aligns.at(i) } else { "left" }))
  let head = columns.map(column => txt(
    ctx,
    "caption",
    ctx.ty.meta * f,
    1.3,
    as-text(column),
    fill: th.primary,
  ))
  let body = rows.map(row => {
    let cells = if type(row) == array { row } else { () }
    range(n).map(i => txt(
      ctx,
      "body",
      ctx.ty.meta * f,
      1.4,
      as-text(if i < cells.len() { cells.at(i) } else { "" }),
      fill: th.ink,
    ))
  })
  table(
    columns: (1fr,) * n,
    align: aligns,
    inset: (x: 10 * px * f, y: 7 * px * f),
    // Horizontal rules only, like the editorial data columns; no outer box.
    stroke: (x: none, y: 1 * px + th.edge),
    table.header(..head),
    table.hline(stroke: 2 * px + th.edge),
    ..body.flatten(),
  )
}

#let render(ctx, el, width, height, f: 1) = {
  let th = ctx.theme
  let data = if type(el) == dictionary { el } else { (:) }
  let table = data.at("table", default: none)
  if type(table) != dictionary {
    return placeholder(ctx, width, height, "表格待补充", detail: "缺少 table 字段")
  }
  let columns = table.at("columns", default: ())
  let columns = if type(columns) == array { columns } else { () }
  let rows = table.at("rows", default: ())
  let rows = if type(rows) == array { rows } else { () }
  let aligns = table.at("align", default: ())
  let aligns = if type(aligns) == array { aligns } else { () }
  let truncated = if rows.len() > max-rows {
    "共 " + str(rows.len()) + " 行，仅显示前 " + str(max-rows) + " 行"
  } else { none }
  let rows = rows.slice(0, calc.min(rows.len(), max-rows))

  let card-pad = 20 * px // `p-5`, same card chrome as the chart element
  let title-gap = 8
  let caption-gap = 8
  let rule-pad = 1 + 8
  let inner-w = width - 2 * card-pad
  let title-text = as-text(table.at("title", default: ""))
  let title = if title-text.trim() == "" {
    none
  } else {
    txt(ctx, "title", ctx.ty.card-title * f, 1.3, title-text)
  }
  let caption = source-caption(ctx, table, f, truncated: truncated)
  let title-h = if title == none { 0pt } else { measure(block(width: inner-w, title)).height }
  let caption-h = measure(block(width: inner-w, caption)).height
  let title-space = if title == none { 0 } else { title-gap }
  let inner-h = height - 2 * card-pad - title-h - caption-h - (title-space + caption-gap + rule-pad) * px * f

  // Data that cannot be laid out shows the placeholder with the reason, never a
  // compile error.
  // A sparse table should not be stretched into a tall card with blank bands:
  // grow it only as far as the widest header still fits its column (so a
  // six-character header never breaks into a lone character), then let the
  // natural-height card float centered in the slot.
  let grow-limit = if columns.len() == 0 {
    1
  } else {
    let column-w = inner-w / columns.len()
    let limit = columns.fold(1.5, (acc, column) => {
      let w = measure(txt(ctx, "caption", ctx.ty.meta, 1.3, as-text(column))).width
      if w <= 0pt { acc } else { calc.min(acc, column-w / (w + 20 * px)) }
    })
    calc.max(1, calc.min(1.5, limit))
  }
  let body = if columns.len() > 0 and rows.len() > 0 and inner-h > 0pt {
    fit-height(
      inner-w,
      inner-h,
      f => table-body(ctx, columns, rows, aligns, f),
      slide-index: ctx.index,
      max: if aspect-of(ctx) == "ratio_16x9" { grow-limit } else {
        calc.min(wide-fit-max, grow-limit)
      },
    )
  } else {
    let detail = if columns.len() == 0 {
      "缺少表头"
    } else if rows.len() == 0 {
      "缺少数据行"
    } else {
      "可用高度不足"
    }
    placeholder(ctx, inner-w, calc.max(0pt, inner-h), "表格待补充", detail: detail)
  }
  let card = block(
    width: width,
    fill: th.paper,
    stroke: if is-editorial(ctx) { (left: 1 * px + th.edge) } else { 1 * px + th.edge },
    radius: th.radius.card * px,
    clip: true,
    pad(
      card-pad,
      {
        if title != none {
          title
          v(title-gap * px * f)
        }
        box(width: inner-w, body)
        v(caption-gap * px * f)
        block(
          width: 100%,
          stroke: (top: 1 * px + th.edge),
          inset: (top: rule-pad * px * f),
          caption,
        )
      },
    ),
  )
  center-v(width, height, card)
}
