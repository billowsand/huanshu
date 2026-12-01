// Element: panels — the side note column of `spotlight`: text / flow / matrix
// / steps panels stacked together and fitted to the available height.
//
//   el.panels : array of { title, kind, icon, tone, body, items, highlight }

#import "../lib/components.typ": *

#let matrix-icons = (
  "i-carbon:map",
  "i-carbon:application",
  "i-carbon:run-mirror",
  "i-carbon:task-view",
  "i-carbon:lightning",
  "i-carbon:network-4",
  "i-carbon:compare",
)

#let panel(ctx, p, f) = {
  let th = ctx.theme
  let ty = ctx.ty
  let tone = tone-of(ctx, p.at("tone", default: none))
  let amber = th.tones.amber
  let meta = ty.meta * f
  let soft = th.ink.transparentize(30%)
  let mode = p.at("kind", default: "text")
  let items = p.at("items", default: ())
  let items = if items == none { () } else { items }
  let highlighted = has(p.at("highlight", default: none))

  let parts = ()
  // Heading
  let icon-name = p.at("icon", default: none)
  parts.push(grid(
    columns: if has(icon-name) { (auto, 1fr) } else { (1fr,) },
    column-gutter: 8 * px,
    align: horizon,
    ..if has(icon-name) { (icon(icon-name, tone.text, ty.icon-lg * f),) },
    txt(ctx, "title", ty.card-title * f, 1.3, p.title),
  ))
  if has(p.at("body", default: none)) {
    parts.push(txt(ctx, "body", meta, 1.45, rich(p.body, emphasis: tone.text), fill: soft))
  }
  if mode == "flow" and items.len() > 0 {
    let last = items.len() - 1
    parts.push(stack(spacing: 4 * px * f, ..items
      .enumerate()
      .map(((i, item)) => {
        let is-last = i == last
        let row = block(
          width: 100%,
          fill: if is-last { amber.bg } else { th.paper },
          stroke: (left: 2 * px + if is-last { amber.solid } else { tone.solid }, rest: 1 * px + th.edge),
          radius: 2 * px,
          inset: (x: 10 * px * f, y: 4 * px + 3 * px * f),
          grid(
            columns: (auto, 1fr),
            column-gutter: 8 * px,
            align: horizon,
            icon(
              if is-last { "i-carbon:rotate-clockwise" } else { p.at("icon", default: "i-carbon:chevron-right") },
              if is-last { th.primary } else { tone.text },
              meta,
            ),
            txt(ctx, "body", meta, 1.35, item, fill: if is-last { th.primary-strong } else { th.ink }),
          ),
        )
        if is-last { (row,) } else {
          (row, align(center, txt(ctx, "caption", ty.caption * f, 1, "↓", fill: th.muted.transparentize(50%))))
        }
      })
      .flatten()))
  } else if mode == "matrix" and items.len() > 0 {
    let last = items.len() - 1
    parts.push(grid(
      columns: (1fr, 1fr),
      gutter: 6 * px * f,
      ..items
        .enumerate()
        .map(((i, item)) => {
          let is-last = i == last
          let top = if is-last or i >= 4 { amber.solid } else { tone.solid }
          let ink = if i <= 3 { tone.text } else if is-last { th.primary-strong } else { th.primary }
          block(
            width: 100%,
            fill: if is-last { amber.bg } else { th.paper },
            stroke: (top: 2 * px + top, rest: 1 * px + th.edge),
            radius: 2 * px,
            inset: (x: 6 * px, y: 3 * px + 3 * px * f),
            grid(
              columns: (auto, 1fr),
              column-gutter: 4 * px,
              align: horizon,
              icon(matrix-icons.at(i, default: "i-carbon:checkmark-outline"), ink, ty.icon-sm * f * 0.875),
              txt(ctx, "body", meta, 1.35, item, fill: if is-last { th.primary-strong } else { th.ink }),
            ),
          )
        }),
    ))
  }
  let steps = if mode == "steps" { items } else { () }
  if has(steps) {
    parts.push(stack(spacing: 8 * px * f, ..steps
      .enumerate()
      .map(((i, step)) => {
        let badge = (8 + 12 * f) * px
        grid(
        columns: (badge, 1fr),
        column-gutter: 8 * px,
        align: horizon,
        box(width: badge, height: badge, fill: tone.solid, stroke: 1 * px + tone.border, radius: 2 * px, align(
          center + horizon,
          // The screen paints the digit in tone.text on tone.solid (invisible);
          // the contrast token is what makes the number readable.
          text(font: ctx.fonts.number, size: ty.caption * 0.85 * f, fill: tone.contrast, str(i + 1)),
        )),
        txt(ctx, "body", meta, 1.45, step, fill: soft),
      )
      })))
  }
  if highlighted {
    parts.push(txt(ctx, "body", meta, 1.45, p.highlight, fill: tone.text))
  }

  block(
    width: 100%,
    // light-notes forces the paper fill (`!important`) with a 3px tone bar on
    // the left; terminal and glass panels are plain glass cards and only pick
    // up the tone tint when the panel carries a `highlight` (see the inline
    // style guard in KeynoteSpotlightSlide.vue).
    fill: if is-terminal(ctx) or is-glass(ctx) { if highlighted { tone.bg } else { th.card } } else { th.paper },
    stroke: if is-terminal(ctx) or is-glass(ctx) { 1 * px + if highlighted { tone.border } else { th.edge } } else {
      (left: 3 * px + tone.solid, rest: 1 * px + if highlighted { tone.border } else { th.edge })
    },
    radius: if is-glass(ctx) { th.radius.card * px } else { 2 * px },
    inset: (x: 10 * px + 6 * px * f, y: 6 * px + 6 * px * f),
    stack(spacing: 8 * px * f, ..parts),
  )
}

#let render(ctx, el, width, height, f: 1) = {
  let data = if type(el) == dictionary { el } else { (:) }
  let panels = data.at("panels", default: ())
  let panels = if panels == none { () } else { panels }
  block(width: width, height: height, fit-height(
    width,
    height,
    f => stack(spacing: 12 * px * f, ..panels.map(p => panel(ctx, p, f))),
    slide-index: ctx.index,
  ))
}
