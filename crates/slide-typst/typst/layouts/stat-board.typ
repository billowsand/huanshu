// stat_board — page frame around the `stats` element. The element owns the
// tile board geometry; this layout adds the standard header and page footnote.

#import "../lib/components.typ": *
#import "../elements/stats.typ" as stats-element

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  gap-after-header: 12,
  (width, avail) => {
    stats-element.render(ctx, (stats: slide.at("stats", default: ())), width, avail)
  },
)
