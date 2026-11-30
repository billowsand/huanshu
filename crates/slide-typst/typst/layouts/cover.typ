// cover — port of KeynoteCoverSlide.vue (+ light-notes `.cover-layout` stationery).
//
// 16:9 keeps the screen version's centered composition. Ultra-wide covers use a
// poster composition instead: the title block on the left, an ornamental index
// on the right. Centering the 16:9 block on a 32:9 canvas leaves the middle
// third of the page filled and both sides empty.

#import "../lib/components.typ": *

#let editorial-cover(ctx, slide) = layout(size => {
  let th = ctx.theme
  let number = if ctx.index < 9 { "0" + str(ctx.index + 1) } else { str(ctx.index + 1) }
  let main-w = calc.min(size.width * 0.7, 1080 * px)
  let gap = 40 * px
  let side-w = size.width - main-w - gap
  txt(ctx, "caption", 12 * px, 1.5, number + " / PRESENTATION", fill: th.muted, tracking: 0.12em)
  v(32 * px)
  let body-h = size.height - 60 * px
  grid(columns: (main-w, side-w), column-gutter: gap, align: horizon,
    fit-height(main-w, body-h, f => {
      let badges = slide.at("badges", default: none)
      if has(badges) {
        txt(ctx, "caption", ctx.ty.caption * f, 1.5, badges.join(" / "), fill: th.primary, tracking: th.tracking.label)
        v(20 * px * f)
      }
      headline(ctx, ctx.ty.cover-title * 1.25 * f, 1.15, slide.title, tracking: th.tracking.title)
      if has(slide.at("subtitle", default: none)) {
        v(24 * px * f)
        txt(ctx, "subtitle", ctx.ty.cover-subtitle * f, 1.5, slide.subtitle, fill: th.muted)
      }
    }, slide-index: ctx.index, center: true),
    block(width: side-w, height: body-h, stroke: (left: 1 * px + th.edge), inset: (left: 28 * px),
      align(center + horizon, text(font: ctx.fonts.number, size: calc.min(210 * px, side-w * 0.62),
        fill: rgb(0, 0, 0, 0), stroke: 1 * px + th.primary.transparentize(25%), weight: "bold", number))),
  )
})

// One badge pill of `.amber-badge.tag-pill`; the theme picks the frame.
#let badge-box(ctx, b, f: 1) = {
  let th = ctx.theme
  let ty = ctx.ty
  // `.amber-badge.tag-pill`: text is `--primary-light` (neutral tone).
  let label = txt(ctx, "caption", ty.subtitle * f, 1.5, b, fill: th.tones.neutral.text, tracking: th.tracking.label)
  if th.deco.double-frame {
    double-box(th.edge, inset: (x: 12 * px, y: 2 * px), label)
  } else if is-glass(ctx) {
    // `.amber-badge`: a 135deg gradient from the primary tint to clear.
    box(
      fill: gradient.linear((th.tones.neutral.bg, 0%), (th.tones.neutral.bg.transparentize(100%), 100%), angle: 45deg),
      stroke: 1 * px + th.tones.neutral.border,
      radius: th.radius.pill * px,
      inset: (x: 12 * px, y: 2 * px),
      label,
    )
  } else if is-editorial(ctx) {
    // Editorial `.amber-badge`: a solid cobalt label with white text.
    box(fill: th.primary, stroke: 1 * px + th.primary, radius: th.radius.pill * px, inset: (x: 12 * px, y: 2 * px), txt(
      ctx,
      "caption",
      ty.subtitle * f,
      1.5,
      b,
      fill: th.tones.neutral.contrast,
      tracking: th.tracking.label,
    ))
  } else {
    // Terminal `.amber-badge`: filled with the primary tint.
    box(fill: th.tones.neutral.bg, stroke: 1 * px + th.tones.neutral.border, radius: th.radius.pill * px, inset: (
      x: 12 * px,
      y: 2 * px,
    ), label)
  }
}

#let badge-row(ctx, badges, f: 1) = badges.map(b => badge-box(ctx, b, f: f)).join(h(12 * px))

// Paper tape (`.cover-layout::before`) and the frame-wide bottom rule, both
// positioned relative to the content box.
#let stationery(ctx, width) = {
  let th = ctx.theme
  if th.deco.tape {
    place(top + left, dx: width / 2 - 48 * px, dy: (34 + 32 - frame-inset.top) * px, rotate(-3deg, rect(
      width: 6 * rem,
      height: 1.35 * rem,
      fill: th.tape,
      stroke: (
        left: (paint: th.tape-edge, thickness: 1 * px, dash: "dashed"),
        right: (paint: th.tape-edge, thickness: 1 * px, dash: "dashed"),
      ),
    )))
  }
  place(top + left, dx: -28 * px, dy: (707.5 - frame-inset.top) * px, divider-line(ctx, (ctx.canvas.w - 28) * px))
}

// Poster composition for 32:9 / 48:9: title block on the left, ornamental
// index on the right, both hung on the same baseline area.
#let wide-cover(ctx, slide) = layout(size => {
  let th = ctx.theme
  let ty = ctx.ty
  let number = if ctx.index < 9 { "0" + str(ctx.index + 1) } else { str(ctx.index + 1) }
  let main-w = size.width * 0.63
  let gap = 56 * px
  let side-w = size.width - main-w - gap
  stationery(ctx, main-w)
  grid(
    columns: (main-w, side-w),
    column-gutter: gap,
    align: horizon,
    fit-height(main-w, size.height, f => {
      let badges = slide.at("badges", default: none)
      if has(badges) {
        badge-row(ctx, badges, f: f)
        v(22 * px * f)
      }
      // Balance the title so a two-line cover headline does not leave one or
      // two characters alone on the second line (`text-wrap: balance`).
      balanced(main-w, headline(ctx, ty.cover-title * f, 1.15, slide.title, tracking: th.tracking.title))
      if has(slide.at("subtitle", default: none)) {        v(0.85 * rem * f)
        txt(ctx, "subtitle", ty.cover-subtitle * f, 1.5, slide.subtitle, fill: if is-terminal(ctx) or is-glass(ctx) {
          th.primary.transparentize(15%)
        } else { th.muted.transparentize(15%) })
      }
      v(1.4 * rem * f)
      divider-line(ctx, 256 * px)
    }, slide-index: ctx.index, center: true, max: wide-fit-max),
    block(width: side-w, height: size.height, {
      place(left + top, rect(width: 1 * px, height: size.height, fill: th.edge))
      place(right + horizon, pad(left: 40 * px, stack(
        spacing: 10 * px,
        align(right, txt(ctx, "caption", ty.caption, 1.5, "幻述 / PRESENTATION", fill: th.muted, tracking: 0.16em)),
        text(
          font: ctx.fonts.number,
          size: calc.min(210 * px, side-w * 0.58),
          fill: rgb(0, 0, 0, 0),
          stroke: 1.2 * px + th.primary.transparentize(30%),
          weight: "bold",
          number,
        ),
      )))
    }),
  )
})

#let render(ctx, slide) = {
  if is-editorial(ctx) { return editorial-cover(ctx, slide) }
  if aspect-of(ctx) != "ratio_16x9" { return wide-cover(ctx, slide) }
  let th = ctx.theme
  let ty = ctx.ty
  let w = ctx.canvas.w
  let content-w = w - frame-inset.left - frame-inset.right
  stationery(ctx, content-w * px)

  let badges = slide.at("badges", default: none)
  let subtitle = slide.at("subtitle", default: none)
  let parts = ()
  if has(badges) {
    parts.push(block(below: 8 * px, badge-row(ctx, badges)))
  }
  parts.push({
    // Balanced so a long cover title does not leave two characters on the
    // second line (`text-wrap: balance`, same as the wide cover).
    headline(ctx, ty.cover-title, 1.15, slide.title, tracking: th.tracking.title)
    if has(subtitle) {
      v(0.75 * rem)
      // `.cover-subtitle`: muted on light-notes, ink on the editorial theme
      // (the deck line under a two-tone headline), 85% primary elsewhere
      // (style.css sets `color: var(--primary); opacity: 0.85`).
      txt(ctx, "subtitle", ty.cover-subtitle, 1.5, subtitle, fill: if is-editorial(ctx) { th.ink } else if is-terminal(ctx) or is-glass(ctx) {
        th.primary.transparentize(15%)
      } else { th.muted.transparentize(15%) })
    }
  })
  parts.push(block(above: 8 * px, divider-line(ctx, 256 * px)))

  block(width: 100%, height: 100%, align(center + horizon, stack(spacing: 24 * px, ..parts.map(p => align(
    center,
    p,
  )))))
}
