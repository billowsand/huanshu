// Frame: split — a main area beside a side column. The split is content-driven:
// a chart or image side takes 7/12, a list/stats side 5/12, otherwise half.

#import "../lib/components.typ": *
#import "../lib/elements.typ" as element

#let slot-elements(slide, slot) = {
  let elements = slide.at("elements", default: ())
  elements.filter(e => e.at("slot", default: "main") == slot)
}

#let is-media(el) = el.at("type", default: "") in ("chart", "media")

#let render-slot(ctx, elements, width, height) = {
  if elements.len() == 0 { return none }
  if elements.len() == 1 { return element.render(ctx, elements.first(), width, height) }
  let each = height / elements.len()
  stack(spacing: 12 * px, ..elements.map(e => element.render(ctx, e, width, each)))
}

#let render(ctx, slide) = content-page(
  ctx,
  slide,
  footer: slide.at("footer", default: none),
  subtitle-gap: 12,
  (width, height) => {
    let main = slot-elements(slide, "main")
    let side = slot-elements(slide, "side")
    if side.len() == 0 { return render-slot(ctx, main, width, height) }
    if main.len() == 0 { return render-slot(ctx, side, width, height) }
    let side-is-media = side.any(is-media)
    let main-is-media = main.any(is-media)
    let share = if main-is-media { 7 / 12 } else if side-is-media { 5 / 12 } else { 1 / 2 }
    let gap = 20 * px
    let main-w = (width - gap) * share
    let side-w = width - gap - main-w
    grid(
      columns: (main-w, side-w),
      column-gutter: gap,
      render-slot(ctx, main, main-w, height),
      render-slot(ctx, side, side-w, height),
    )
  },
)
