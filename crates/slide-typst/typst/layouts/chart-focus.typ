// chart_focus — page frame around interpretation points (left) and the
// `chart` element (right). The element owns the chart card chrome, plot and
// source badge; the layout keeps the two-column split and the points column
// (the shared `list.bullets` variant).

#import "../lib/components.typ": *
#import "../elements/chart.typ" as chart-element
#import "../elements/list.typ" as list-element

#let gap = 20 // `gap-5` between the columns

#let render(ctx, slide) = content-page(ctx, slide, footer: slide.at("footer", default: none), subtitle-gap: 12, (
  width,
  avail,
) => {
  let points = slide.at("points", default: ())
  let points = if points == none { () } else { points }
  // Wide pages give the chart two thirds of the body: the interpretation
  // points are short, the chart is the hero.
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
      chart-element.render(ctx, (chart: slide.at("chart", default: none)), right-w, avail - 16 * px * f, f: f),
    )
  }
  fit-page(ctx, width, avail, build)
})
