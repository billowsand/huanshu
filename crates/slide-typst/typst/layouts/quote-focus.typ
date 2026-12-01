// quote_focus — interpretation points (left) beside the pull quote (right).
// The quote element owns the card chrome, the quotation mark and the
// attribution; the layout keeps the two-column split and the points column
// (the shared `list.bullets` variant). A standalone quotation with no points
// fills the whole body instead of leaving an empty column.

#import "../lib/components.typ": *
#import "../elements/quote.typ" as quote-element
#import "../elements/list.typ" as list-element

#let gap = 20 // `gap-5` between the columns

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), subtitle-gap: 12, (
  width,
  avail,
) => {
  let points = slide.at("points", default: ())
  let points = if points == none { () } else { points }
  let quote = (quote: slide.at("quote", default: none))
  if points.len() == 0 {
    return fit-page(ctx, width, avail, f => quote-element.render(ctx, quote, width, avail, f: f))
  }
  // The quotation is the hero: two thirds of the body on wide pages, 7/12 on 16:9.
  let left-share = if aspect-of(ctx) == "ratio_16x9" { 5 / 12 } else { 1 / 3 }
  let left-w = (width - gap * px) * left-share
  let right-w = width - gap * px - left-w

  let build(f) = {
    let left = list-element.bullets(ctx, points, f)
    v(16 * px * f) // `mt-4`
    grid(
      columns: (left-w, right-w),
      column-gutter: gap * px,
      center-v(left-w, avail - 16 * px * f, left),
      quote-element.render(ctx, quote, right-w, avail - 16 * px * f, f: f),
    )
  }
  fit-page(ctx, width, avail, build)
})
