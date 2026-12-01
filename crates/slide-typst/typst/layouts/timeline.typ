// timeline — page frame around the `timeline` element. The element owns the
// axis geometry; this layout only adds the standard header and page footnote.

#import "../lib/components.typ": *
#import "../elements/timeline.typ" as timeline-element

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), footer-gap: 12, (
  width,
  avail,
) => {
  timeline-element.render(ctx, (events: slide.at("timeline_events", default: ())), width, avail)
})
