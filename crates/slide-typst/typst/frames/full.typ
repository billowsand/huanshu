// Frame: full — one content area under the standard header/footer. The page
// may carry one element (the common case) or several stacked vertically.

#import "../lib/components.typ": *
#import "../lib/elements.typ" as element

#let slot-elements(slide, slot: "main") = {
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

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  (width, height) => render-slot(ctx, slot-elements(slide), width, height),
)
