// feature_grid — page frame around the `cards` element (`grid` variant):
// feature cards with a toned header band, aligned field rows and a note bar.

#import "../lib/components.typ": *
#import "../elements/cards.typ" as cards-element

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, (width, avail) => {
  cards-element.render(ctx, (
    variant: "grid",
    cards: slide.at("cards", default: ()),
    note: slide.at("note", default: none),
  ), width, avail)
})
