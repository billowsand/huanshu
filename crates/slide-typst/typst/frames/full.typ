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
  let each = height / elements.len()
  stack(spacing: 12 * px, ..elements.map(e => element.render(ctx, e, width, each)))
}

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  (width, height) => render-slot(ctx, slot-elements(slide), width, height),
)
