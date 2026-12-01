// Frame: stack — a top band above the main area (numbers above a chart, a
// banner image above a list). The band height follows the element type.
//
//   top slot     main slot
//   bottom slot  (optional, below main)

#import "../lib/components.typ": *
#import "../lib/elements.typ" as element

#let slot-elements(slide, slot) = {
  let elements = slide.at("elements", default: ())
  elements.filter(e => e.at("slot", default: "main") == slot)
}

#let render-slot(ctx, elements, width, height) = {
  if elements.len() == 0 { return none }
  if elements.len() == 1 { return element.render(ctx, elements.first(), width, height) }
  // The stack's 12px gaps are part of the slot's height, not extra: without
  // subtracting them the last element extends 12px * (n - 1) past the body.
  let gap = 12 * px
  let each = calc.max(0pt, (height - gap * (elements.len() - 1)) / elements.len())
  stack(spacing: gap, ..elements.map(e => element.render(ctx, e, width, each)))
}

#let band-share(elements) = {
  if elements.any(e => e.at("type", default: "") == "stats") { 0.28 }
  else if elements.any(e => e.at("type", default: "") == "media") { 0.4 }
  else if elements.any(e => e.at("type", default: "") == "list") { 0.35 }
  else { 0.3 }
}

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  (width, height) => {
    let top = slot-elements(slide, "top")
    let main = slot-elements(slide, "main")
    let bottom = slot-elements(slide, "bottom")
    let gap = 14 * px
    let top-h = if top.len() == 0 { 0pt } else { height * band-share(top) }
    let bottom-h = if bottom.len() == 0 { 0pt } else { height * band-share(bottom) }
    let main-h = height - top-h - bottom-h - (if top.len() > 0 { gap } else { 0pt }) - (
      if bottom.len() > 0 { gap } else { 0pt }
    )
    stack(
      spacing: gap,
      ..if top.len() > 0 { (render-slot(ctx, top, width, top-h),) } else { () },
      render-slot(ctx, main, width, main-h),
      ..if bottom.len() > 0 { (render-slot(ctx, bottom, width, bottom-h),) } else { () },
    )
  },
)
