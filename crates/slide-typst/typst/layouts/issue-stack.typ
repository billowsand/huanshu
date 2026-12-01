// issue_stack — page frame around the `cards` element (`stack` variant):
// equal-height problem cards with a left-aligned footnote.

#import "../lib/components.typ": *
#import "../elements/cards.typ" as cards-element

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, gap-after-header: 20, (width, avail) => {
  cards-element.render(ctx, (
    variant: "stack",
    cards: slide.at("cards", default: ()),
    footer: slide.at("footer", default: none),
  ), width, avail)
})
