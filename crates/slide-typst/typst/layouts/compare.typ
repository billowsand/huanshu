// compare — page frame around the `compare` element. The element draws the
// two-column comparison; this layout keeps the page footnote (dropped when it
// repeats one of the side conclusions, as before) and the standard header.

#import "../lib/components.typ": *
#import "../elements/compare.typ" as compare-element

#let clean(s) = if s == none { "" } else { str(s).replace(regex("\s"), "") }

#let render(ctx, slide) = {
  let data = slide.at("compare_data", default: none)
  let data = if data == none { (:) } else { data }
  let sides = (
    data.at("left", default: (title: "左侧", tone: "blue", items: ())),
    data.at("right", default: (title: "右侧", tone: "amber", items: ())),
  )
  let footer = slide.at("footer", default: none)
  let footer = if clean(footer) != "" and not sides.any(s => clean(s.at("conclusion", default: none)) == clean(
    footer,
  )) { footer }

  content-page(ctx, slide, footer: footer, gap-after-header: 20, (w, h) => {
    compare-element.render(ctx, data, w, h)
  })
}
