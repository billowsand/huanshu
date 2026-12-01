// Legacy layout registry: `kind` → renderer. The v2 preset adapter reuses
// these renderers so the 22 existing compositions keep their exact geometry.

#import "cover.typ" as cover
#import "feature-grid.typ" as feature-grid
#import "step-flow.typ" as step-flow
#import "compare.typ" as compare
#import "swot.typ" as swot
#import "spotlight.typ" as spotlight
#import "media.typ" as media
#import "section-intro.typ" as section-intro
#import "issue-stack.typ" as issue-stack
#import "closing.typ" as closing
#import "overview.typ" as overview
#import "timeline.typ" as timeline
#import "process.typ" as process
#import "split-layers.typ" as split-layers
#import "section-list.typ" as section-list
#import "focus-example.typ" as focus-example
#import "outcome-grid.typ" as outcome-grid
#import "center-grid.typ" as center-grid
#import "chart-focus.typ" as chart-focus
#import "table-focus.typ" as table-focus
#import "quote-focus.typ" as quote-focus
#import "stat-board.typ" as stat-board

#let layouts = (
  cover: cover.render,
  feature_grid: feature-grid.render,
  step_flow: step-flow.render,
  compare: compare.render,
  swot: swot.render,
  spotlight: spotlight.render,
  media: media.render,
  section_intro: section-intro.render,
  issue_stack: issue-stack.render,
  closing: closing.render,
  overview: overview.render,
  timeline: timeline.render,
  process: process.render,
  split_layers: split-layers.render,
  section_list: section-list.render,
  focus_example: focus-example.render,
  outcome_grid: outcome-grid.render,
  center_grid: center-grid.render,
  chart_focus: chart-focus.render,
  table_focus: table-focus.render,
  quote_focus: quote-focus.render,
  stat_board: stat-board.render,
)
