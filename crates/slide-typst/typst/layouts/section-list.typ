// section_list — page frame around the `list` element (`numbered` variant):
// ruled cards led by a stamped step number or icon.

#import "../lib/components.typ": *
#import "../elements/list.typ" as list-element

#let render(ctx, slide) = content-page(ctx, slide, subtitle-gap: 12, (width, avail) => {
  list-element.render(ctx, (
    variant: "numbered",
    items: slide.at("list_items", default: ()),
  ), width, avail)
})
