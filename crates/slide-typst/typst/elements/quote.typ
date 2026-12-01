// Element: quote — a pull-quote card. An oversized quotation mark, the words in
// the title role, and the attribution below a short accent rule.
//
//   el.quote.text        : quotation text (required)
//   el.quote.attribution : author / source (optional)
//
// Invalid or missing data renders a placeholder instead of failing the compile:
// a single broken quote must not take the whole deck's export down with it.

#import "../lib/components.typ": *
#import "../lib/media.typ" as media-lib
#import "../lib/chart.typ": as-text

#let placeholder(ctx, w, h, label, detail: none) = media-lib.placeholder(
  ctx, w, h, label, detail: detail,
  icon-name: "i-carbon:quotes", icon-ratio: 0.3,
  radius: ctx.theme.radius.card * px,
)

#let card-pad = 28 * px
#let rule-width = 36 * px

#let body(ctx, text, attribution, f) = {
  let th = ctx.theme
  // Carbon's quotes glyph reads as a typographic opening mark; the accent keeps
  // it decorative instead of competing with the words.
  icon("i-carbon:quotes", th.primary, ctx.ty.icon-hero * f)
  v(12 * px * f)
  txt(ctx, "title", ctx.ty.title * f, 1.35, text)
  if attribution != none {
    v(18 * px * f)
    block(width: rule-width * f, stroke: (top: 2 * px + th.primary))
    v(10 * px * f)
    txt(ctx, "body", ctx.ty.meta * f, 1.45, "—— " + attribution, fill: th.muted)
  }
}

#let render(ctx, el, width, height, f: 1) = {
  let th = ctx.theme
  let data = if type(el) == dictionary { el } else { (:) }
  let quote = data.at("quote", default: none)
  if type(quote) != dictionary {
    return placeholder(ctx, width, height, "引文待补充", detail: "缺少 quote 字段")
  }
  let text = as-text(quote.at("text", default: "")).trim()
  if text == "" {
    return placeholder(ctx, width, height, "引文待补充", detail: "缺少引文正文")
  }
  let attribution = quote.at("attribution", default: none)
  let attribution = if attribution != none {
    let value = as-text(attribution).trim()
    if value == "" { none } else { value }
  } else { none }

  let inner-w = width - 2 * card-pad
  let inner-h = calc.max(0pt, height - 2 * card-pad)
  let fitted = if inner-h > 0pt {
    fit-height(
      inner-w,
      inner-h,
      f => body(ctx, text, attribution, f),
      slide-index: ctx.index,
      // Wide canvases have extra height to fill; 16:9 keeps its exact geometry.
      max: if aspect-of(ctx) == "ratio_16x9" { 1 } else { wide-fit-max },
    )
  } else {
    body(ctx, text, attribution, 1)
  }
  let card = block(
    width: width,
    height: height,
    fill: th.paper,
    stroke: 1 * px + th.edge,
    radius: th.radius.card * px,
    clip: true,
    pad(card-pad, center-v(inner-w, inner-h, fitted)),
  )
  card
}
