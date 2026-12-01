// section_intro — page frame around the lead sheet and the `cards` element
// (`agenda` variant): a cocoa lead sheet (badge, title, sub-topic count, note)
// beside indexed agenda cards.
//
// Card grid per count (16:9): ≤2 one column; 3 one column with index | text |
// icon rows; 4 two columns; 5 two on top, three below; 6 three columns.
// Wide ratios (32:9 / 48:9) stack the cards as full-width agenda rows: one
// column, two past six cards. Unlike the screen version, card titles are never
// cut off: everything shrinks together until it fits.

#import "../lib/components.typ": *
#import "../elements/cards.typ" as cards-element

#let card-limits = (ratio_16x9: 6, ratio_32x9: 8, ratio_48x9: 12)

// Lead column share of the width (`gridCols` in the Vue template).
#let lead-shares = (ratio_16x9: 0.7 / 2.0, ratio_32x9: 0.25 / 1.75, ratio_48x9: 0.2 / 2.2)

// ── Lead sheet ────────────────────────────────────────────────────────────────

#let lead-parts(ctx, slide, count, f) = {
  let lead = ctx.theme.lead
  let ty = ctx.ty
  let terminal = is-terminal(ctx)
  let parts = ()
  let badge = slide.at("badge", default: none)
  let badge = if has(badge) { badge } else { "章节导览" }
  parts.push(label-bar(ctx, badge, colors: (bg: lead.badge-bg, border: lead.badge-border, text: lead.badge-ink)))
  parts.push({
    txt(ctx, "title", ty.title * f, 1.18, slide.title, fill: lead.ink, tracking: ctx.theme.tracking.title)
    v(0.85 * rem * f)
    // `.section-intro__divider` is a `.slide-title-divider` (160px wide); on
    // light-notes it keeps the lead sheet's soft tint instead of primary.
    divider-line(ctx, 10 * rem, height: 2 * px, faded: true, paint: lead.soft.transparentize(35%))
  })
  if has(slide.at("subtitle", default: none)) {
    // `max-width: 24rem`: never wider than the sheet itself.
    parts.push(layout(size => block(
      width: calc.min(24 * rem, size.width),
      // `.section-intro__subtitle` has no color of its own: it inherits the
      // lead sheet's ink (the glass themes) instead of the muted soft ink.
      txt(ctx, "subtitle", ty.note * f, 1.7, rich(slide.subtitle), fill: if is-glass(ctx) {
        lead.ink
      } else { lead.soft }),
    )))
  }
  parts.push({
    line(length: 100%, stroke: 1 * px + lead.rule)
    v(1 * rem * f)
    // Terminal overrides `.section-intro__meta-label` to the 0.06em label tracking.
    txt(ctx, "caption", ty.caption * f, 1.5, "本章关注", fill: lead.soft, tracking: if terminal {
      ctx.theme.tracking.label
    } else { 0.22em })
    v(0.45 * rem * f)
    // `.section-intro__meta-value` is `--success-light` outside light-notes.
    txt(ctx, "body", ty.body-strong * f, 1.5, str(count) + " 个子主题", fill: if terminal or is-glass(ctx) {
      ctx.theme.tones.green.text
    } else { lead.ink })
  })
  if has(slide.at("note", default: none)) {
    parts.push(block(
      stroke: (left: 3 * px + lead.note-rule),
      inset: (left: 0.85 * rem),
      // `.section-intro__note` keeps the plain ink color outside light-notes.
      txt(ctx, "body", ty.meta * f, 1.45, rich(slide.note, emphasis: lead.ink), fill: if terminal or is-glass(
        ctx,
      ) {
        ctx.theme.ink
      } else { lead.soft }),
    ))
  }
  parts
}

#let lead-sheet(ctx, slide, count, width, height) = {
  let lead = ctx.theme.lead
  let pad = 28 * px
  let inner-w = width - 2 * pad
  let inner-h = height - 2 * pad
  let min-gap = 16 * px
  let natural(f) = {
    let parts = lead-parts(ctx, slide, count, f)
    parts.map(p => measure(block(width: inner-w, p)).height).sum() + min-gap * (parts.len() - 1)
  }
  let f = fit-scale(natural, inner-h)
  if f == none {
    overflow-marker(ctx.index, natural(fit-min), inner-h)
    f = fit-min
  }
  block(
    width: width,
    height: height,
    fill: lead.fill,
    stroke: 1 * px + lead.border,
    // Terminal forces every card radius to 2px; glass uses its 12px cards.
    radius: if is-terminal(ctx) or is-glass(ctx) { ctx.theme.radius.card * px } else { 3 * px },
    inset: pad,
    clip: true,
    // `justify-content: space-between`: first part on top, last at the bottom.
    stack(..lead-parts(ctx, slide, count, f).intersperse(1fr)),
  )
}

// ── Page ──────────────────────────────────────────────────────────────────────

#let render(ctx, slide) = layout(size => {
  let aspect = aspect-of(ctx)
  let cards = slide.at("cards", default: ())
  let cards = if cards == none { () } else { cards }
  let cards = cards.slice(0, calc.min(cards.len(), card-limits.at(aspect)))
  // This layout has no `py-4`: it spans the frame minus a 12px band.
  let height = size.height + 8 * px
  let gap = 1.25 * rem
  let lead-w = (size.width - gap) * lead-shares.at(aspect)

  section-num(ctx, slide.at("section", default: none))
  // Placed, not flowed: the 4px reach above and below the content area would
  // otherwise push the page past its bottom margin onto a new page.
  place(top + left, dy: -4 * px, grid(
    columns: (lead-w, size.width - gap - lead-w),
    column-gutter: gap,
    lead-sheet(ctx, slide, cards.len(), lead-w, height),
    if cards.len() > 0 { cards-element.render(ctx, (variant: "agenda", cards: cards), size.width - gap - lead-w, height) },
  ))
})
