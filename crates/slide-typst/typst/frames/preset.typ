// Preset frame: a v2 page whose `layout` is one of the 22 legacy compositions.
// The elements are projected back to the flat fields that layout reads, so the
// old geometry and theme branches are reused byte for byte.
//
// This is the bridge that lets the wire format move to `layout + elements[]`
// without re-implementing 21 layouts; new combinations use the generic frames.

#import "../lib/components.typ": *
#import "../layouts/registry.typ": layouts

#let find(elements, kind) = {
  let found = elements.filter(e => e.at("type", default: "") == kind)
  if found.len() == 0 { none } else { found.first() }
}

#let field(element, key, default: none) = if element == none {
  default
} else { element.at(key, default: default) }

#let legacy(slide) = {
  let elements = slide.at("elements", default: ())
  let cards = find(elements, "cards")
  let list = find(elements, "list")
  let media = find(elements, "media")
  let panels = find(elements, "panels")
  let layers = find(elements, "layers")
  let example = find(elements, "example")
  let stats = find(elements, "stats")
  let timeline = find(elements, "timeline")
  let steps = find(elements, "steps")
  let phases = find(elements, "phases")
  let compare = find(elements, "compare")
  let swot = find(elements, "swot")
  let chart = find(elements, "chart")
  let table = find(elements, "table")
  let quote = find(elements, "quote")
  (
    ..slide,
    kind: slide.at("layout", default: ""),
    cards: field(cards, "cards", default: ()),
    overview_items: field(cards, "cards", default: ()),
    center_items: field(cards, "cards", default: ()),
    points: field(list, "items", default: ()),
    list_items: field(list, "items", default: ()),
    left_items: field(list, "items", default: ()),
    stats: field(stats, "stats", default: ()),
    timeline_events: field(timeline, "events", default: ()),
    steps: field(steps, "steps", default: ()),
    direction: field(steps, "direction", default: "horizontal"),
    phases: field(phases, "phases", default: ()),
    compare_data: compare,
    swot_data: swot,
    chart: field(chart, "chart", default: none),
    table: field(table, "table", default: none),
    quote: field(quote, "quote", default: none),
    panels: field(panels, "panels", default: ()),
    side_width: field(panels, "side_width", default: none),
    layers: field(layers, "layers", default: ()),
    layers_title: field(layers, "title", default: none),
    example_title: field(example, "title", default: none),
    example_body: field(example, "body", default: none),
    ranking_title: field(example, "ranking_title", default: none),
    ranking: field(example, "ranking", default: ()),
    media_items: field(media, "media_items", default: ()),
    media_layout: field(media, "layout", default: none),
    placeholder: field(media, "placeholder", default: none),
    images: field(media, "images", default: ()),
    image: field(media, "image", default: none),
  )
}

#let render(ctx, slide) = {
  let kind = slide.at("layout", default: "")
  let renderer = layouts.at(kind, default: none)
  if renderer == none { return none }
  renderer(ctx, legacy(slide))
}
