// Frame registry: `slide.layout` → renderer.
//
// Generic frames place elements into slots; the 22 preset ids route through
// `preset.typ`, which reconstructs the flat fields of the matching legacy
// layout. That keeps old decks pixel-identical while new pages can use any
// element combination.

#import "full.typ" as full
#import "split.typ" as split
#import "stack.typ" as stack
#import "grid.typ" as grid
#import "preset.typ" as preset

#let frames = (
  full: full.render,
  split: split.render,
  stack: stack.render,
  grid: grid.render,
  cover: preset.render,
  closing: preset.render,
  overview: preset.render,
  section_intro: preset.render,
  feature_grid: preset.render,
  outcome_grid: preset.render,
  issue_stack: preset.render,
  section_list: preset.render,
  center_grid: preset.render,
  timeline: preset.render,
  step_flow: preset.render,
  process: preset.render,
  compare: preset.render,
  swot: preset.render,
  stat_board: preset.render,
  chart_focus: preset.render,
  table_focus: preset.render,
  quote_focus: preset.render,
  focus_example: preset.render,
  split_layers: preset.render,
  spotlight: preset.render,
  media: preset.render,
)
