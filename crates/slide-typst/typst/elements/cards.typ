// Element: cards — the generic card collection. `variant` picks the visual:
//
//   grid    feature cards with a toned header band and aligned field rows
//   outcome result cards with a toned top bar, icon, copy and tag
//   stack   equal-height problem cards (heading + summary + keyword pills)
//   agenda  numbered agenda cards (section_intro / overview)
//   icon    icon tiles (center_grid)
//
// Each variant owns its own fit strategy because the page area it fills is
// different; the frame only hands over the rectangle.

#import "cards-grid.typ" as grid
#import "cards-outcome.typ" as outcome
#import "cards-stack.typ" as stack
#import "cards-agenda.typ" as agenda
#import "cards-icon.typ" as icon

#let render(ctx, el, width, height, ..args) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let variant = data.at("variant", default: "grid")
  if variant == "grid" {
    grid.render(ctx, data, width, height, ..args)
  } else if variant == "outcome" {
    outcome.render(ctx, data, width, height, ..args)
  } else if variant == "stack" {
    stack.render(ctx, data, width, height, ..args)
  } else if variant == "agenda" {
    agenda.render(ctx, data, width, height, ..args)
  } else if variant == "icon" {
    icon.render(ctx, data, width, height, ..args)
  } else {
    none
  }
}
