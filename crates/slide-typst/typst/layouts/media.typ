// media — 图文页：文字要点与图片的多种相对位置，图片区按张数选构图。
//
// The layout is manual: `media_items` is written by the editor's "insert media" action,
// never by the generator. `media_layout` picks the text position; the image composition
// depends on how many images the page carries (1 hero / 2 columns / 1+2 / 2×2 / 3×2).
//
// All modes are static. A "slideshow" of many images is represented by consecutive pages
// (the editor's split action), which keeps thumbnails, presentation and PDF 1:1.

#import "../lib/components.typ": *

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

#let placeholder(ctx, width, height, label, detail: none) = block(
  width: width,
  height: height,
  fill: ctx.theme.paper,
  stroke: 1 * px + ctx.theme.edge,
  radius: if is-glass(ctx) { ctx.theme.radius.card * px } else { 4 * px },
  {
    let body = {
      let ink = ctx.theme.ink.transparentize(60%)
      align(center, icon("i-carbon:image", ink, calc.min(ctx.ty.icon-hero, height * 0.35)))
      v(12 * px)
      align(center, txt(ctx, "caption", ctx.ty.meta, 1.45, label, fill: ink))
      if detail != none {
        align(center, txt(ctx, "code", ctx.ty.caption * 0.8, 1.4, detail, fill: ink))
      }
    }
    center-v(width, height, body)
  },
)

// `object-contain`, centered, never upscaling raster images past their pixel size.
#let contained(info, box-w, box-h) = {
  let natural-w = info.width * px
  let natural-h = info.height * px
  let scale = calc.min(box-w / natural-w, box-h / natural-h)
  let scale = if info.vector { scale } else { calc.min(scale, 1) }
  let (iw, ih) = (natural-w * scale, natural-h * scale)
  block(width: box-w, height: box-h, {
    v((box-h - ih) / 2)
    h((box-w - iw) / 2)
    box(width: iw, height: ih, radius: 8 * px, clip: true, image(info.path, width: iw, height: ih))
  })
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
        placeholder(ctx, inner-w, image-h, "图片缺失", detail: reference)
      } else {
        block(
          width: inner-w,
          height: image-h,
          fill: th.media-bg,
          radius: 6 * px,
          clip: true,
          contained(info, inner-w, image-h),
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
    return placeholder(ctx, width, height, placeholder-text)
  }
  block(width: width, height: height, media-grid(ctx, items, width, height, f, wide, feature: feature))
}

// ── Text side ─────────────────────────────────────────────────────────────────

#let point-row(ctx, point, index, f) = {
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

#let text-column(ctx, points, f) = stack(
  spacing: 16 * px * f,
  ..points.enumerate().map(((i, point)) => point-row(ctx, point, i, f)),
)

// 文字太多列时（竖图只占很窄一条，文字区会很宽）把要点排成两栏：一栏三十多个字
// 一行读起来比七十个字一行舒服。
#let text-columns(ctx, points, f) = {
  let half = calc.ceil(points.len() / 2)
  let left = points.slice(0, half)
  let right = points.slice(half, points.len())
  let gap = 24 * px * f
  let col-w = (100% - gap) / 2
  grid(
    columns: (1fr, 1fr),
    column-gutter: gap,
    text-column(ctx, left, f),
    if right.len() > 0 { text-column(ctx, right, f) } else { none },
  )
}

// 图片区该占正文多宽：按“所有图在正文高度下并排”的自然宽度算，并夹在 24%–72%。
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

// ── Page ──────────────────────────────────────────────────────────────────────

// The wide header band leaves the body the whole canvas; the layout splits text
// and images itself below it.
#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), subtitle-gap: 12, (width, avail) => {
  let th = ctx.theme
  let items = slide.at("media_items", default: ())
  let items = if items == none { () } else { items }
  let points = slide.at("points", default: ())
  let points = if points == none { () } else { points }
  let has-text = points.len() > 0
  let requested = slide.at("media_layout", default: "auto")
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
  let placeholder-text = slide.at("placeholder", default: default-placeholder)
  let note = slide.at("note", default: none)
  let note-h = if has(note) and str(note).trim() != "" {
    measure(block(width: width, note-bar(ctx, "i-carbon:idea", note))).height + 12 * px
  } else { 0pt }
  let body-h = calc.max(avail - note-h, 120 * px)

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
      fit-height(text-w, body-h, f => text-columns(ctx, points, f), slide-index: ctx.index, center: true, max: text-max)
    } else {
      fit-height(text-w, body-h, f => text-column(ctx, points, f), slide-index: ctx.index, center: true, max: text-max)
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
})
