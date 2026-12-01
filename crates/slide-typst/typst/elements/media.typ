// Element: media — 图文页：文字要点与图片的多种相对位置，图片区按张数选构图。
//
// `media_items` is written by the editor's "insert media" action, never by the
// generator. `layout` picks the text position; the image composition depends on
// how many images the page carries (1 hero / 2 columns / 1+2 / 2×2 / 3×2).
//
//   el.media_items : array of { reference, caption }
//   el.points      : array of { title, body } (text column; may be empty)
//   el.layout      : auto | right | left | top | bottom | gallery | feature
//   el.placeholder : text shown when there are no images
//   el.note        : optional note bar under the body
//
// All modes are static. A "slideshow" of many images is represented by
// consecutive pages (the editor's split action), which keeps thumbnails,
// presentation and PDF 1:1.

#import "../lib/components.typ": *
#import "../lib/media.typ" as media-lib
#import "list.typ" as list-element

#let default-placeholder = "还没有插入素材"
#let max-caption-chars = 48

#let truncate(text, n) = {
  let clusters = text.clusters()
  if clusters.len() <= n { text } else { clusters.slice(0, n).join("") + "…" }
}

#let as-caption(value) = {
  if not has(value) { return none }
  let text = str(value).trim()
  if text == "" { none } else { truncate(text, max-caption-chars) }
}

// One image cell with its caption underneath. Each cell is its own paper card so the
// caption never floats on the page background. `f` scales the caption with the text column.
#let tile(ctx, item, width, height, f, caption: true) = {
  let th = ctx.theme
  let reference = item.at("reference", default: "")
  let info = ctx.assets.at(reference, default: none)
  let cap = if caption { as-caption(item.at("caption", default: none)) } else { none }
  let pad = 6 * px
  let inner-w = calc.max(width - 2 * pad, 32 * px)
  let inner-h = calc.max(height - 2 * pad, 48 * px)
  let cap-size = ctx.ty.caption * f
  // `measure()` on a `line-box` was returning zero inside the nested grid; reserve a
  // fixed number of lines by cell width instead. Captions are truncated above.
  let cap-lines = if inner-w >= 700 * px { 2 } else if inner-w >= 360 * px { 3 } else { 4 }
  let cap-h = if cap == none { 0pt } else { cap-size * 1.35 * cap-lines + 6 * px }
  let image-h = calc.max(inner-h - cap-h, 40 * px)
  block(
    width: width,
    height: height,
    fill: th.paper,
    stroke: 1 * px + th.edge,
    radius: 4 * px,
    inset: pad,
    clip: true,
    {
      if info == none {
        media-lib.placeholder(ctx, inner-w, image-h, "图片缺失", detail: reference)
      } else {
        block(
          width: inner-w,
          height: image-h,
          fill: th.media-bg,
          radius: 6 * px,
          clip: true,
          media-lib.contained(info, inner-w, image-h),
        )
      }
      if cap != none {
        v(6 * px)
        txt(ctx, "caption", cap-size, 1.35, rich(cap), fill: th.muted)
      }
    },
  )
}

#let feature-media(ctx, items, width, height, f) = {
  let gap = 8 * px
  let rest = items.slice(1, calc.min(6, items.len()))
  if rest.len() == 0 { return tile(ctx, items.at(0), width, height, f) }
  let strip-h = calc.min(calc.max(64 * px, height * 0.2), height * 0.35)
  let main-h = height - strip-h - gap
  let strip-w = (width - gap * (rest.len() - 1)) / rest.len()
  let parts = (
    tile(ctx, items.at(0), width, main-h, f),
    grid(
      columns: (strip-w,) * rest.len(),
      column-gutter: gap,
      ..rest.map(item => tile(ctx, item, strip-w, strip-h, f, caption: false)),
    ),
  )
  stack(spacing: gap, ..parts)
}

#let media-grid(ctx, items, width, height, f, wide, feature: false) = {
  if items.len() == 0 { return none }
  let gap = 8 * px
  let count = items.len()
  // 超宽页（32:9 / 48:9）一律一行等高铺开：页面很矮，「主图 + 缩略条」会把主图压成
  // 细条，3×2 又让每格太小；一行铺开反而每张更大。
  if wide {
    let cell-w = (width - gap * (count - 1)) / count
    return grid(
      columns: (cell-w,) * count,
      column-gutter: gap,
      ..items.map(item => tile(ctx, item, cell-w, height, f)),
    )
  }
  if feature { return feature-media(ctx, items, width, height, f) }
  if count == 1 {
    tile(ctx, items.at(0), width, height, f)
  } else if count == 2 {
    let cell-w = (width - gap) / 2
    grid(columns: (cell-w,) * 2, column-gutter: gap, ..items.map(item => tile(ctx, item, cell-w, height, f)))
  } else if count == 3 {
    let left-w = (width - gap) * 2 / 3
    let right-w = width - gap - left-w
    let cell-h = (height - gap) / 2
    grid(
      columns: (left-w, right-w),
      rows: (cell-h, cell-h),
      column-gutter: gap,
      row-gutter: gap,
      grid.cell(rowspan: 2, tile(ctx, items.at(0), left-w, height, f)),
      tile(ctx, items.at(1), right-w, cell-h, f),
      tile(ctx, items.at(2), right-w, cell-h, f),
    )
  } else if count == 4 {
    let cell-w = (width - gap) / 2
    let cell-h = (height - gap) / 2
    grid(
      columns: (cell-w,) * 2,
      rows: (cell-h,) * 2,
      column-gutter: gap,
      row-gutter: gap,
      ..items.map(item => tile(ctx, item, cell-w, cell-h, f)),
    )
  } else {
    let cell-w = (width - gap * 2) / 3
    let cell-h = (height - gap) / 2
    grid(
      columns: (cell-w,) * 3,
      rows: (cell-h, cell-h),
      column-gutter: gap,
      row-gutter: gap,
      ..items.map(item => tile(ctx, item, cell-w, cell-h, f)),
    )
  }
}

#let media-card(ctx, items, width, height, f, wide, feature: false, placeholder-text: default-placeholder) = {
  if items.len() == 0 {
    return media-lib.placeholder(ctx, width, height, placeholder-text)
  }
  block(width: width, height: height, media-grid(ctx, items, width, height, f, wide, feature: feature))
}

// ── Text side ─────────────────────────────────────────────────────────────────
//
// The numbered point column and its two-column split are the shared
// `list.bullets` variant; only the horizontal band used by `top` / `bottom`
// stays here.

// 图片区该占正文多宽：按“所有图在正文高度下并排”的自然宽度算，并夹在 16%–72%。
// 竖截图（0.6:1）只占 13% 的页宽——固定 8/12 的图片区会在两侧留下大片空底。
#let media-column-share(ctx, items, height, width) = {
  if items.len() == 0 or width <= 0pt { return 0.5 }
  let total = items.fold(0.0, (sum, item) => {
    let info = ctx.assets.at(item.at("reference", default: ""), default: none)
    let ratio = if info == none or info.height == 0 { 16 / 9 } else { info.width / info.height }
    sum + ratio
  })
  calc.clamp(height * total / width, 0.16, 0.72)
}

#let text-row(ctx, points, f) = {
  let n = points.len()
  grid(
    columns: (1fr,) * n,
    column-gutter: 12 * px * f,
    ..points.enumerate().map(((i, point)) => {
      let th = ctx.theme
      block(width: 100%, {
        txt(ctx, "number", ctx.ty.caption * f, 1.4, str(i + 1), fill: th.primary)
        v(2 * px * f)
        txt(ctx, "title", ctx.ty.card-title * f, 1.3, point.at("title", default: ""))
        if has(point.at("body", default: none)) and str(point.at("body", default: "")).trim() != "" {
          v(4 * px * f)
          txt(ctx, "body", ctx.ty.caption * f, 1.45, rich(point.at("body", default: "")), fill: th.ink.transparentize(30%))
        }
      })
    }),
  )
}

// ── Element ───────────────────────────────────────────────────────────────────

#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let th = ctx.theme
  let items = data.at("media_items", default: ())
  let items = if items == none { () } else { items }
  let points = data.at("points", default: ())
  let points = if points == none { () } else { points }
  let has-text = points.len() > 0
  let requested = data.at("layout", default: "auto")
  let requested = if has(requested) { str(requested) } else { "auto" }
  let wide = aspect-of(ctx) != "ratio_16x9"
  // Wide pages give the text column the height of a 16:9 page next to a
  // portrait screenshot, so a handful of points would sit in the upper half.
  // Let the column grow (fonts, paddings and gaps together) until it fills.
  let text-max = if wide { 1.3 } else { 1 }
  let layout = if requested == "auto" {
    if not has-text { "gallery" } else if items.len() >= 5 { "feature" } else { "right" }
  } else { requested }
  let layout = if not has-text and layout in ("right", "left", "top", "bottom") { "gallery" } else { layout }
  let feature = layout == "feature"
  let placeholder-text = data.at("placeholder", default: default-placeholder)
  let note = data.at("note", default: none)
  let note-h = if has(note) and str(note).trim() != "" {
    measure(block(width: width, note-bar(ctx, "i-carbon:idea", note))).height + 12 * px
  } else { 0pt }
  let body-h = calc.max(height - note-h, 120 * px)

  let content = if items.len() == 0 {
    media-card(ctx, items, width, body-h, 1, wide, placeholder-text: placeholder-text)
  } else if layout == "gallery" {
    media-card(ctx, items, width, body-h, 1, wide, feature: feature, placeholder-text: placeholder-text)
  } else if layout == "top" or layout == "bottom" {
    let text = fit-height(width, body-h * 0.42, f => text-row(ctx, points, f), slide-index: ctx.index, max: text-max)
    let text-h = measure(block(width: width, text)).height
    let media-h = calc.max(body-h - text-h - 16 * px, 120 * px)
    let media = media-card(ctx, items, width, media-h, 1, wide, feature: feature, placeholder-text: placeholder-text)
    if layout == "top" { stack(spacing: 16 * px, text, media) } else { stack(spacing: 16 * px, media, text) }
  } else {
    let share = media-column-share(ctx, items, body-h, width)
    let media-w = width * share
    let text-w = width - media-w - 20 * px
    let text = if text-w > width * 0.48 and points.len() >= 2 {
      fit-height(text-w, body-h, f => list-element.bullet-columns(ctx, points, f), slide-index: ctx.index, center: true, max: text-max)
    } else {
      fit-height(text-w, body-h, f => list-element.bullets(ctx, points, f), slide-index: ctx.index, center: true, max: text-max)
    }
    let media = media-card(ctx, items, media-w, body-h, 1, wide, feature: feature, placeholder-text: placeholder-text)
    if layout == "left" {
      grid(columns: (media-w, text-w), column-gutter: 20 * px, media, text)
    } else {
      grid(columns: (text-w, media-w), column-gutter: 20 * px, text, media)
    }
  }

  content
  if has(note) and str(note).trim() != "" {
    v(12 * px)
    note-bar(ctx, "i-carbon:idea", note)
  }
}
