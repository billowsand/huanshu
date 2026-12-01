// center_grid — page frame around the `cards` element (`icon` variant): a
// centered column — badge, title with an optional accent line, a short rule, a
// grid of toned icon tiles and a footnote — vertically centered on the page.
//
// 16:9 keeps the screen version's `max-w-2xl` (672px) grid cap; wide pages
// split into a hero column (badge/title/accent/footer) and a tile grid.

#import "../lib/components.typ": *
#import "../elements/cards.typ" as cards-element

#let column(ctx, slide, width, f) = {
  let th = ctx.theme
  let items = slide.at("center_items", default: ())
  let items = if items == none { () } else { items }
  let badge = slide.at("badge", default: none)
  let accent = slide.at("accent", default: none)
  // `column` only runs on 16:9; wide pages use the hero/tiles split in `render`.
  let gap = 20 * px * f // `gap-5`

  align(center, tag-pill(ctx, if has(badge) { badge } else { "总结" }, size: ctx.ty.subtitle * f))
  v(gap)
  // Title and accent are separate lines (`<br>`), each wrapped in balance.
  let title-line(value, fill) = align(center, balanced(width, txt(
    ctx,
    "title",
    ctx.ty.title * f,
    1.18,
    value,
    fill: fill,
    tracking: th.tracking.title,
  )))
  title-line(slide.title, th.ink)
  // The screen's `text="var(--primary)"` on the accent span never applies (the
  // attributify value is dropped), so the accent line renders in ink.
  if has(accent) { title-line(accent, if is-terminal(ctx) or is-glass(ctx) { th.ink } else { th.primary }) }
  v(12 * px * f)
  align(center, divider-line(ctx, calc.min(256 * px, width), height: 2 * px, faded: true))
  v(16 * px * f + gap) // `.slide-header` margin-bottom, then the column gap
  if items.len() > 0 {
    let grid-w = calc.min(672 * px, width)
    align(center, block(width: grid-w, cards-element.render(
      ctx,
      (variant: "icon", cards: items),
      grid-w,
      0pt,
      f: f,
    )))
  }
  let footer = slide.at("footer", default: none)
  if has(footer) {
    v(gap + 8 * px * f)
    align(center, txt(ctx, "caption", ctx.ty.meta * f, 1.45, rich(footer)))
  }
}

// Hero column of the *16:9* page — kept for the centered composition only;
// wide pages use the shared full-width header instead.
#let hero-column(ctx, slide, width, f) = {
  let th = ctx.theme
  let badge = slide.at("badge", default: none)
  let accent = slide.at("accent", default: none)
  let footer = slide.at("footer", default: none)
  let title-line(value, fill) = txt(
    ctx,
    "title",
    ctx.ty.title * f,
    1.18,
    value,
    fill: fill,
    tracking: th.tracking.title,
  )
  stack(
    spacing: 16 * px * f,
    tag-pill(ctx, if has(badge) { badge } else { "总结" }, size: ctx.ty.subtitle * f),
    title-line(slide.title, th.ink),
    ..if has(accent) {
      (title-line(accent, if is-terminal(ctx) or is-glass(ctx) { th.ink } else { th.primary }),)
    },
    divider-line(ctx, calc.min(200 * px, width), height: 2 * px, faded: true),
    ..if has(footer) {
      (txt(ctx, "caption", ctx.ty.meta * f, 1.45, rich(footer)),)
    },
  )
}

#let render(ctx, slide) = layout(size => {
  let aspect = aspect-of(ctx)
  let items = slide.at("center_items", default: ())
  let items = if items == none { () } else { items }
  if aspect == "ratio_16x9" {
    fit-height(size.width, size.height, f => column(ctx, slide, size.width, f), slide-index: ctx.index, center: true)
  } else {
    // 32:9 / 48:9: a centered memo column leaves two thirds of the canvas
    // empty. Use the shared full-width header band, then lay the tiles out
    // across the whole canvas — four to a row, since the page is twice as wide
    // as it is tall.
    let badge = if has(slide.at("badge", default: none)) { slide.badge } else { "总结" }
    let header = block(width: size.width, wide-header(
      ctx,
      slide,
      size.width,
      badge: badge,
      accent: slide.at("accent", default: none),
    ))
    let head-h = measure(header).height
    let footer = slide.at("footer", default: none)
    let foot = if has(footer) {
      block(width: size.width, align(center, txt(ctx, "caption", ctx.ty.meta, 1.45, rich(footer))))
    } else { none }
    let foot-h = if foot == none { 0pt } else { measure(foot).height + 14 * px }
    let avail = size.height - head-h - foot-h
    header
    if items.len() > 0 {
      block(
        width: size.width,
        height: avail,
        fit-height(size.width, avail, f => cards-element.render(
          ctx,
          (variant: "icon", cards: items),
          size.width,
          avail,
          f: f,
        ), slide-index: ctx.index, center: true, max: wide-fit-max),
      )
    }
    if foot != none {
      v(14 * px)
      foot
    }
  }
})
