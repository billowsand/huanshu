// Element registry: stable element type id → render function.
//
// Frames dispatch through `render` once slides carry `elements[]` (P2). Until
// then each layout imports its element directly; the registry exists so the
// type ids, the Rust `SlideElement` variants and Typst cannot drift apart.
//
// Contract for every renderer:
//   render(ctx, el, width, height) -> content
// The element fills exactly `width × height`; it never draws the page header,
// footer, section number or takeaway band.

#import "../elements/swot.typ" as swot
#import "../elements/compare.typ" as compare
#import "../elements/timeline.typ" as timeline
#import "../elements/steps.typ" as steps
#import "../elements/example.typ" as example
#import "../elements/chart.typ" as chart
#import "../elements/table.typ" as table
#import "../elements/quote.typ" as quote
#import "../elements/stats.typ" as stats
#import "../elements/layers.typ" as layers
#import "../elements/panels.typ" as panels
#import "../elements/media.typ" as media
#import "../elements/list.typ" as list
#import "../elements/cards.typ" as cards
#import "../elements/phases.typ" as phases

#let renderers = (
  swot: swot.render,
  compare: compare.render,
  timeline: timeline.render,
  steps: steps.render,
  example: example.render,
  chart: chart.render,
  table: table.render,
  quote: quote.render,
  stats: stats.render,
  layers: layers.render,
  panels: panels.render,
  media: media.render,
  list: list.render,
  cards: cards.render,
  phases: phases.render,
)

/// Every element type with a renderer; the Rust side is checked against this.
#let known = renderers.keys()

/// Render one element, or `none` for an unknown type (frames draw a placeholder).
#let render(ctx, el, width, height, ..args) = {
  let kind = if type(el) == dictionary { el.at("type", default: "") } else { "" }
  let renderer = renderers.at(kind, default: none)
  if renderer == none { return none }
  renderer(ctx, el, width, height, ..args)
}
