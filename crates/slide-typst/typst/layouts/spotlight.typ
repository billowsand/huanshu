// spotlight — page frame around a mounted image (or image set) and the
// `panels` element (a fitted column of note panels).
//
// Differences from the screen version, on purpose:
// - `images` is a carousel on screen; a PDF page cannot rotate, so all images
//   are tiled (up to 6, then a "+N" badge).
// - The side column is fitted by measurement instead of the `sideScale`
//   character-count buckets, which is what overflowed on dense panels.

#import "../lib/components.typ": *
#import "../lib/media.typ" as media-lib
#import "../elements/panels.typ" as panels-element

#let default-side = 288 // `w-72`

// Tailwind width class → CSS px: `w-80`, `w-[360px]`, `w-1/3` (of content width);
// a bare percentage (`42%`, the editor schema's format) is also of content width.
#let side-width(value, content-w) = {
  if not has(value) { return default-side }
  let m = str(value).match(regex("^(\d+(?:\.\d+)?)%$"))
  if m != none { return content-w * float(m.captures.at(0)) / 100 }
  let m = str(value).match(regex("^w-(\d+(?:\.\d+)?)$"))
  if m != none { return float(m.captures.at(0)) * 4 }
  let m = str(value).match(regex("^w-\[(\d+(?:\.\d+)?)px\]$"))
  if m != none { return float(m.captures.at(0)) }
  let m = str(value).match(regex("^w-(\d+)/(\d+)$"))
  if m != none { return content-w * int(m.captures.at(0)) / int(m.captures.at(1)) }
  default-side
}

// ── Media ─────────────────────────────────────────────────────────────────────

#let media(ctx, slide, w, h) = {
  let th = ctx.theme
  let refs = slide.at("images", default: ())
  let refs = if has(refs) { refs } else if has(slide.at("image", default: none)) { (slide.image,) } else { () }
  let label = slide.at("placeholder", default: none)
  let label = if has(label) { label } else { "图片待补充" }
  let frame = 6 // cream mat inside the hairline frame
  let inner-w = w - 2 * (frame + 1) * px
  let inner-h = h - 2 * (frame + 1) * px

  let body = if refs.len() == 0 {
    media-lib.placeholder(ctx, inner-w, inner-h, label)
  } else if refs.len() == 1 {
    let info = ctx.assets.at(refs.first(), default: none)
    if info == none {
      media-lib.placeholder(ctx, inner-w, inner-h, label, detail: "图片缺失：" + refs.first())
    } else { media-lib.contained(info, inner-w, inner-h) }
  } else {
    let shown = refs.slice(0, calc.min(refs.len(), 6))
    let (cols, rows) = media-lib.tile-grid(shown.len())
    let gap = 8 * px
    let pad = 8 * px
    let tile-w = (inner-w - 2 * pad - gap * (cols - 1)) / cols
    let tile-h = (inner-h - 2 * pad - gap * (rows - 1)) / rows
    block(inset: pad, grid(
      columns: (tile-w,) * cols,
      rows: (tile-h,) * rows,
      gutter: gap,
      ..shown
        .enumerate()
        .map(((i, reference)) => {
          let info = ctx.assets.at(reference, default: none)
          let tile = if info == none {
            media-lib.placeholder(ctx, tile-w, tile-h, "图片缺失", detail: reference)
          } else { media-lib.contained(info, tile-w, tile-h) }
          if i == shown.len() - 1 and refs.len() > shown.len() {
            // Images beyond the sixth are summarized, not silently dropped.
            tile
            place(bottom + right, dx: -6 * px, dy: -6 * px, box(
              fill: th.primary.transparentize(15%),
              radius: 2 * px,
              inset: (x: 8 * px, y: 2 * px),
              txt(ctx, "number", ctx.ty.caption, 1.4, "+" + str(refs.len() - shown.len()), fill: th.paper),
            ))
          } else { tile }
        }),
    ))
  }

  block(
    width: w,
    height: h,
    fill: th.paper,
    stroke: 1 * px + th.edge,
    radius: if is-glass(ctx) { th.radius.card * px } else { 2 * px },
    inset: frame * px,
    block(width: 100%, height: 100%, fill: th.media-bg, clip: true, body),
  )
}

// ── Page ──────────────────────────────────────────────────────────────────────

#let render(ctx, slide) = layout(size => {
  let th = ctx.theme
  let label-tone = tone-of(ctx, slide.at("label_tone", default: none), default: "blue")
  let label = slide.at("label", default: none)
  let label = if has(label) { label } else { "章节细化" }
  let header = block(width: size.width, grid(
    columns: (auto, 1fr),
    column-gutter: 12 * px,
    align: horizon,
    // Terminal `.tag-pill` radius is 2px, glass 999px.
    box(fill: label-tone.bg, stroke: 1 * px + label-tone.border, radius: if is-terminal(ctx) or is-glass(ctx) {
      th.radius.pill * px
    } else { 4 * px }, inset: (x: 10 * px, y: 2 * px), txt(
      ctx,
      "caption",
      ctx.ty.subtitle,
      1.5,
      label,
      fill: label-tone.text,
    )),
    txt(ctx, "title", ctx.ty.title, 1.18, slide.title, tracking: th.tracking.title),
  ))
  let gap = 16 * px
  let body-h = size.height - measure(header).height - gap
  let side-w = side-width(slide.at("side_width", default: none), size.width / px) * px
  let side-w = calc.min(side-w, size.width * 0.5)
  let media-w = size.width - side-w - 20 * px

  header
  v(gap)
  grid(
    columns: (media-w, side-w),
    column-gutter: 20 * px,
    media(ctx, slide, media-w, body-h),
    panels-element.render(ctx, (panels: slide.at("panels", default: ())), side-w, body-h),
  )
})
