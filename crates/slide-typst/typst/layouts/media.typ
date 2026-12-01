// media — page frame around the `media` element (text points + image
// composition + optional note bar). The element decides the composition from
// `layout` and the image count; this layout adds the header, footnote and the
// standard bottom band.

#import "../lib/components.typ": *
#import "../elements/media.typ" as media-element

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), subtitle-gap: 12, (
  width,
  avail,
) => {
  media-element.render(ctx, (
    media_items: slide.at("media_items", default: ()),
    points: slide.at("points", default: ()),
    layout: slide.at("media_layout", default: "auto"),
    placeholder: slide.at("placeholder", default: none),
    note: slide.at("note", default: none),
  ), width, avail)
})
