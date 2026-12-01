// Shared image primitives for the elements that show bitmap or vector assets.
//
// `placeholder` and `contained` were copied verbatim into `chart`, `media` and
// `spotlight`; they live here so a theme change touches one file.

#import "components.typ": *

/// Placeholder for a missing or unreadable image (or chart).
///
/// `icon-name` / `icon-ratio` are the only differences between the chart and
/// photo variants: the chart uses its own glyph at 30% of the box height, the
/// photo placeholder uses the image glyph at 35%.
#let placeholder(
  ctx,
  width,
  height,
  label,
  detail: none,
  icon-name: "i-carbon:image",
  icon-ratio: 0.35,
  radius: auto,
) = block(
  width: width,
  height: height,
  fill: ctx.theme.paper,
  stroke: 1 * px + ctx.theme.edge,
  // Media / spotlight round only on the glass themes; the chart card uses the
  // theme's card radius everywhere (the two differed before the extraction).
  radius: if radius == auto {
    if is-glass(ctx) { ctx.theme.radius.card * px } else { 4 * px }
  } else { radius },
  {
    let body = {
      let ink = ctx.theme.ink.transparentize(60%)
      align(center, icon(icon-name, ink, calc.min(ctx.ty.icon-hero, height * icon-ratio)))
      v(12 * px)
      align(center, txt(ctx, "caption", ctx.ty.meta, 1.45, label, fill: ink))
      if detail != none {
        align(center, txt(ctx, "code", ctx.ty.caption * 0.8, 1.4, detail, fill: ink))
      }
    }
    center-v(width, height, body)
  },
)

/// `object-contain`, centered, never upscaling raster images past their pixel
/// size (`max-w-full max-h-full`); rounded like the screen's `rounded-lg`.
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

/// Columns × rows for a 1–6 image gallery.
#let tile-grid(n) = if n <= 1 { (1, 1) } else if n == 2 { (2, 1) } else if n <= 4 { (2, 2) } else { (3, 2) }
