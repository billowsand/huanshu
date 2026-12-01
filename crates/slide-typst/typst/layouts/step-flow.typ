// step_flow — page frame around the `steps` element. The element decides
// horizontal vs vertical geometry; this layout adds the header and footnote.

#import "../lib/components.typ": *
#import "../elements/steps.typ" as steps-element

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), (w, h) => {
  steps-element.render(ctx, (
    steps: slide.at("steps", default: ()),
    direction: slide.at("direction", default: "horizontal"),
  ), w, h)
})
