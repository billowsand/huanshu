// process — page frame around the `phases` element: a drawn header, a topbar
// (subtitle tag + summary card), the phase board, and a centered footnote.
//
// The element owns the per-phase columns and their density/fit; this layout
// owns the page chrome and the height left for the board.

#import "../lib/components.typ": *
#import "../elements/phases.typ" as phases-element

#let render(ctx, slide) = layout(size => {
  let th = ctx.theme
  let phases = slide.at("phases", default: ())
  let phases = if phases == none { () } else { phases }
  let d = phases-element.density(phases)
  let gap = d.gap * rem
  // No `py-4` here: the slide spans the frame from 4px below its top edge to
  // its bottom edge, i.e. 12px above and 16px below this content area.
  let width = size.width
  let height = size.height + 28 * px

  let header = block(width: width, {
    txt(ctx, "title", ctx.ty.title, 1.18, slide.title, tracking: th.tracking.title)
    v(0.6 * rem)
    divider-line(ctx, 100%, height: 2 * px, faded: true)
  })
  // Subtitle tag and summary card share one row (`.process-topbar`).
  let topbar = {
    let parts = ()
    if has(slide.at("subtitle", default: none)) {
      parts.push(box(
        fill: th.tones.neutral.bg,
        stroke: 1 * px + th.tones.neutral.border,
        radius: if is-glass(ctx) { th.radius.pill * px } else { 2 * px },
        inset: (x: 12 * px, y: 2 * px),
        txt(ctx, "subtitle", ctx.ty.subtitle, 1.5, slide.subtitle, fill: th.tones.neutral.text, tracking: th.tracking.label),
      ))
    }
    if has(slide.at("summary", default: none)) {
      parts.push(block(
        fill: th.paper,
        stroke: 1 * px + th.edge,
        radius: if is-terminal(ctx) or is-glass(ctx) { th.radius.card * px } else { 4 * px },
        inset: (x: 1 * rem, y: 0.75 * rem),
        grid(
          columns: (42 * px, 1fr),
          column-gutter: 0.75 * rem,
          align: horizon,
          divider-line(ctx, 42 * px, height: 2 * px),
          txt(ctx, "body", ctx.ty.body-tight, 1.45, slide.summary, fill: th.muted),
        ),
      ))
    }
    // One row like the flex topbar: the tag keeps its width, the summary takes the rest.
    if parts.len() > 0 {
      grid(columns: (auto,) * (parts.len() - 1) + (1fr,), column-gutter: 0.875 * rem, align: horizon, ..parts)
    }
  }
  let footer = if has(slide.at("footer", default: none)) {
    block(width: width, inset: (top: 0.15 * rem), align(center, txt(ctx, "body", ctx.ty.body-tight, 1.5, rich(slide.footer), fill: th.muted)))
  }
  let topbar-h = if topbar == none { 0pt } else { measure(block(width: width, topbar)).height }
  let footer-h = if footer == none { 0pt } else { measure(footer).height + gap }
  // The topbar is a flex child even when empty, so both gaps always apply.
  let board-h = height - 4 * px - measure(header).height - gap - topbar-h - gap - footer-h - 4 * px

  section-num(ctx, slide.at("section", default: none))
  place(top + left, dy: -12 * px, block(width: width, height: height, inset: (top: 4 * px), {
    header
    v(gap)
    if topbar != none { topbar }
    v(gap)
    v(4 * px)
    phases-element.render(ctx, (phases: phases), width, board-h)
    if footer != none {
      v(gap)
      footer
    }
  }))
})
