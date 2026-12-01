// Element: example — the annotated example sheet on the right of
// `focus_example`: an example title and body, a rule, then an optional ranked
// list ("correct order") with muted rows.
//
//   el.title         : example title (defaults to "类比")
//   el.body          : example prose
//   el.ranking_title : optional heading above the ranked list
//   el.ranking       : array of { index, label, meta, muted }
//
// `f` is the page fit factor supplied by the frame during the transition to
// slot-level fitting; it multiplies every font size and inset.

#import "../lib/components.typ": *

#let ranking-row(ctx, item, f) = {
  let th = ctx.theme
  let muted = item.at("muted", default: false) == true
  // `opacity: 0.4` on the whole row, border included.
  let fade(c) = if muted { c.transparentize(60%) } else { c }
  let size = ctx.ty.caption * f
  let meta = item.at("meta", default: none)
  block(
    width: 100%,
    stroke: (bottom: (paint: fade(th.edge), thickness: 1 * px, dash: "dashed")),
    inset: (bottom: 2.4 * px * f),
    grid(
      columns: (auto, 1fr),
      column-gutter: 8 * px * f,
      txt(ctx, "number", size, 1.5, str(item.at("index", default: "")), fill: fade(if muted { th.muted } else { th.primary })),
      txt(ctx, "body", size, 1.5, fill: fade(th.ink), {
        rich(str(item.at("label", default: "")))
        if has(meta) { text(fill: fade(th.ink.transparentize(50%)), rich(" （" + str(meta) + "）")) }
      }),
    ),
  )
}

#let body(ctx, el, f) = {
  let th = ctx.theme
  let title = el.at("title", default: none)
  txt(ctx, "title", ctx.ty.card-title * f, 1.3, if has(title) { title } else { "类比" })
  let text = el.at("body", default: none)
  if has(text) {
    v(12 * px * f)
    txt(ctx, "body", ctx.ty.caption * f, 1.625, rich(text), fill: th.ink.transparentize(30%))
  }
  let ranking = el.at("ranking", default: ())
  if has(ranking) {
    v(16 * px * f)
    divider-line(ctx, 100%)
    v(16 * px * f)
    let ranking-title = el.at("ranking_title", default: none)
    if has(ranking-title) {
      txt(ctx, "body", ctx.ty.meta * f, 1.5, ranking-title)
      v(8 * px * f)
    }
    stack(spacing: 8 * px * f, ..ranking.map(item => ranking-row(ctx, item, f)))
  }
}

#let sheet-pad = 23 * px

#let natural-height(ctx, el, width, f: 1) = {
  measure(block(width: width - 2 * sheet-pad, body(ctx, el, f))).height + 2 * sheet-pad
}

#let render(ctx, el, width, height, f: 1) = {
  let th = ctx.theme
  let data = if type(el) == dictionary { el } else { (:) }
  if th.deco.double-frame {
    block(
      width: width,
      height: height,
      fill: th.sheet,
      stroke: 1 * px + th.edge,
      radius: 2 * px,
      inset: 2 * px,
      block(width: 100%, height: 100%, stroke: 1 * px + th.edge, radius: 1 * px, inset: sheet-pad - 2 * px, body(
        ctx,
        data,
        f,
      )),
    )
  } else {
    block(
      width: width,
      height: height,
      fill: th.sheet,
      stroke: 1 * px + th.edge,
      radius: th.radius.sheet * px,
      inset: sheet-pad,
      body(ctx, data, f),
    )
  }
}
