// swot — page frame around the `swot` element: a 2×2 matrix of quadrants plus
// an optional strategy bar. The element owns the body geometry; this layout
// only adds the standard content-page header, footer and bottom band.

#import "../lib/components.typ": *
#import "../elements/swot.typ" as swot-element

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 24, gap-after-header: 16, (w, h) => {
  swot-element.render(ctx, slide.at("swot_data", default: (:)), w, h)
})
