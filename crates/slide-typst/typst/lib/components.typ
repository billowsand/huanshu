// Building blocks shared by the slide layouts. Every function takes `ctx`:
//   theme  – color tokens of the active theme (themes/*.typ)
//   ty     – type sizes for this slide's type scale (base.typ `type-sizes`)
//   fonts  – font fallback lists per role (title, subtitle, body, caption, number, code)
//   canvas – (w, h) of the slide in CSS px

#import "base.typ": *

// Content area of a standard layout, measured from the Vue canvas:
// `.slide-shell` padding 12/14 + `.slide-shell__frame` padding 22/28/24, plus the
// templates' `py-4`. Layouts without `py-4` (cover) compensate locally.
#let frame-inset = (left: 42, right: 42, top: 50, bottom: 52)

// The deck's aspect ratio, from the page canvas. Layouts use this rather than
// a slide's own `aspect_ratio` field, which older or hand-edited slides may lack.
#let aspect-of(ctx) = if ctx.canvas.w >= 3840 { "ratio_48x9" } else if ctx.canvas.w >= 2560 {
  "ratio_32x9"
} else { "ratio_16x9" }

#let tone-aliases = (
  indigo: "blue",
  purple: "blue",
  violet: "blue",
  teal: "green",
  emerald: "green",
  rose: "red",
)

#let tone-of(ctx, name, default: "amber") = {
  // A missing or non-string tone (`null` from hand-edited JSON, a model that
  // wrote a tone name the theme does not know) must degrade to neutral instead
  // of failing the whole deck: one bad field would break the compile.
  let resolve(n) = {
    let n = if type(n) == str { n } else { "neutral" }
    tone-aliases.at(n, default: n)
  }
  let fallback = ctx.theme.tones.at(resolve(default), default: ctx.theme.tones.amber)
  if has(name) { ctx.theme.tones.at(resolve(name), default: fallback) } else { fallback }
}

// The terminal themes (light-terminal / dark-terminal) flatten the stationery
// decorations of light-notes into plain panel cards; their CSS forces solid
// primary dividers, filled pills and single 1px borders, so layouts branch on
// this where the theme dictionary has no matching switch. The editorial theme
// (light-editorial) is flat in the same way and shares these branches.
#let is-terminal(ctx) = ctx.theme.family in ("terminal", "editorial")

// The editorial theme (light-editorial, src/themes/editorial.css): terminal
// geometry plus a few newspaper touches — ink title rules, solid cobalt
// badges and the two-tone cover / closing headline.
#let is-editorial(ctx) = ctx.theme.family == "editorial"

// The dark glass themes (dark-yellow / dark-blue) live in src/style.css alone:
// no per-layout CSS ever applies, so the raw Vue template styles win — glass
// cards (12px), pill radii, primary→transparent gradient rules. Branch on this
// where the result differs from both light-notes and the terminal overrides.
#let is-glass(ctx) = ctx.theme.family == "glass"

// `.slide-title-divider` / `.divider-amber` / `.process-summary__line`: a solid
// primary rule on the terminal themes, 65% primary on light-notes, and on the
// dark glass themes a primary→transparent gradient (full opacity for
// `.divider-amber`, 50% for `.slide-title-divider`). A 1px line cannot carry a
// horizontal gradient in Typst, so the glass variant is a thin gradient rect.
// `paint` overrides the rule color on the non-glass themes (e.g. the
// section-intro divider uses the lead sheet's soft ink on light-notes).
#let divider-line(ctx, length, height: 1 * px, faded: false, paint: auto) = {
  if is-glass(ctx) {
    let base = if faded { ctx.theme.primary.transparentize(50%) } else { ctx.theme.primary }
    rect(
      width: length,
      height: height,
      radius: height / 2,
      fill: gradient.linear((base, 0%), (base.transparentize(100%), 100%), angle: 0deg),
    )
  } else if is-editorial(ctx) {
    // Ink rules at their CSS height: 2px under titles, 1px elsewhere.
    line(length: length, stroke: height + ctx.theme.ink)
  } else {
    // 65% primary on light-notes, solid on the terminal themes; both draw 1px.
    line(length: length, stroke: 1 * px + if is-terminal(ctx) { ctx.theme.primary } else if paint != auto {
      paint
    } else { ctx.theme.primary.transparentize(35%) })
  }
}

// Text in a role font with CSS-like line height. Plain strings route through
// `rich()` so converted math spans (and the small HTML subset) render here too.
#let txt(ctx, role, size, lh, body, fill: auto, ..args) = line-box(
  size,
  lh,
  text(
    font: ctx.fonts.at(role),
    weight: if is-editorial(ctx) and role in ("title", "number") { "bold" } else { "regular" },
    fill: if fill == auto { ctx.theme.ink } else { fill },
    ..args,
    if type(body) == str { rich(body) } else { body },
  ),
)

// Two-tone headline split (light-editorial): after the first full-width comma /
// colon / bar or em dash (ASCII `:` / `|` only before whitespace), skipping the
// whitespace that follows — the same rule as src/utils/titleTail.ts. Returns
// (head, tail), or none when there is no split.
#let title-tail(title) = {
  if type(title) != str or title.contains("$") { return none }
  let m = title.match(regex("[，：｜]|——|[:|]\\s"))
  if m == none { return none }
  let tail = title.slice(m.end).trim(at: start)
  if title.slice(0, m.start).trim() == "" or tail == "" { return none }
  (title.slice(0, m.end), tail)
}

// Cover / closing headline: on the editorial theme the tail after the split
// is set in the accent on its own line (`.semantic-title__tail`); everywhere
// else this is a plain title `txt`.
#let headline(ctx, size, lh, title, ..args) = {
  let split = if is-editorial(ctx) { title-tail(title) } else { none }
  if split == none { return txt(ctx, "title", size, lh, title, ..args) }
  txt(ctx, "title", size, lh, split.at(0), ..args)
  txt(ctx, "title", size, lh, split.at(1), fill: ctx.theme.primary, ..args)
}

// Large chapter number in the top-right corner (`.section-num`). The theme's
// `deco.section-num` picks the style: "outline" is the giant stroked digit of
// light-notes, "meta" a small muted label (the terminal themes' `.section-num`).
#let section-num(ctx, value) = {
  if not has(value) { return }
  if ctx.theme.deco.section-num == "meta" {
    // `.section-num` keeps its `top: 16px; right: 32px` box in the frame, i.e.
    // 21px above and 5px inside the content area's corner (measured: x 1233
    // right edge, y 29). Left at the corner it sat level with the title and,
    // on section_intro, under the cards.
    place(top + right, dx: -5 * px, dy: -21 * px, text(
      font: ctx.fonts.number,
      size: ctx.ty.meta,
      fill: ctx.theme.muted,
      tracking: 0.08em,
      str(value),
    ))
  } else {
    place(
      top + right,
      dx: -4 * px,
      dy: -22 * px,
      text(
        font: ctx.fonts.number,
        size: ctx.ty.section-num,
        fill: rgb(0, 0, 0, 0),
        stroke: 1 * px + ctx.theme.section-num-stroke,
        top-edge: 0.9em,
        str(value),
      ),
    )
  }
}

// Full-width neutral label bar: the TagBadge subtitle (`.tag-pill` under
// light-notes) stretches across its flex column instead of hugging the text.
#let label-bar(ctx, value, size: auto, colors: none) = {
  let t = if colors == none { ctx.theme.tones.neutral } else { colors }
  block(
    width: 100%,
    fill: t.bg,
    stroke: 1 * px + t.border,
    radius: ctx.theme.radius.pill * px,
    inset: (x: 12 * px, y: 2 * px),
    txt(
      ctx,
      "subtitle",
      if size == auto { ctx.ty.subtitle } else { size },
      1.5,
      value,
      fill: t.text,
      tracking: ctx.theme.tracking.label,
    ),
  )
}

// Title, rule and optional subtitle (`.slide-header` + TagBadge subtitle).
#let slide-header(ctx, slide, subtitle-gap: 8) = {
  let th = ctx.theme
  txt(ctx, "title", ctx.ty.title, 1.18, slide.title, tracking: th.tracking.title)
  v(0.6 * rem)
  if is-editorial(ctx) {
    line(length: 100%, stroke: 1 * px + th.edge)
  } else { divider-line(ctx, 100%, height: 2 * px, faded: true) }
  v(1 * rem)
  if has(slide.at("subtitle", default: none)) {
    v(subtitle-gap * px)
    if is-editorial(ctx) {
      txt(ctx, "subtitle", ctx.ty.subtitle, 1.5, slide.subtitle, fill: th.muted)
    } else { label-bar(ctx, slide.subtitle) }
  }
}

// Centered footnote under the content (`.slide-footnote`).
#let footnote-line(ctx, value, gap: 16) = {
  if not has(value) { return none }
  v(gap * px)
  align(center, txt(ctx, "caption", ctx.ty.caption, 1.5, rich(value)))
}

// Neutral or toned label pill (`.tag-pill` under light-notes).
#let tag-pill(ctx, value, tone: none, size: auto) = {
  let t = if tone == none { ctx.theme.tones.neutral } else { tone }
  box(
    fill: t.bg,
    stroke: 1 * px + t.border,
    radius: ctx.theme.radius.pill * px,
    inset: (x: 12 * px, y: 2 * px),
    txt(
      ctx,
      "caption",
      if size == auto { ctx.ty.subtitle } else { size },
      1.5,
      value,
      fill: t.text,
      tracking: ctx.theme.tracking.label,
    ),
  )
}

// Header band of a wide (32:9 / 48:9) content page.
//
// A 16:9 header puts one line of title at the top left and leaves the rest of
// that row empty; a title *column* (the previous approach) then leaves most of
// the column empty instead, and the body loses a third of the width. Neither
// uses an ultra-wide canvas well.
//
// This band spans the full width and reads like a briefing header: the section
// tag (or a badge pill) and title on the left, the subtitle as a right-aligned
// claim on the same baseline, a hairline underneath. The body then gets the
// whole width below it, so a page can hold three or four real columns instead
// of two and a half.
//
// `badge` / `accent` let center_grid reuse the band: its pill replaces the
// section tag and its second title line sits under the title.
#let wide-header(ctx, slide, width, badge: none, accent: none) = {
  let th = ctx.theme
  let section = slide.at("section", default: none)
  let subtitle = slide.at("subtitle", default: none)
  let lead = ()
  if badge != none {
    lead.push(tag-pill(ctx, badge, size: ctx.ty.subtitle))
  } else if has(section) {
    lead.push(txt(ctx, "number", ctx.ty.meta, 1.4, section, fill: th.primary, tracking: 0.12em))
  }
  lead.push(txt(ctx, "title", ctx.ty.title * 1.04, 1.14, slide.title, tracking: th.tracking.title))
  if has(accent) {
    lead.push(txt(
      ctx,
      "title",
      ctx.ty.title * 1.04,
      1.14,
      accent,
      fill: if is-terminal(ctx) or is-glass(ctx) { th.ink } else { th.primary },
      tracking: th.tracking.title,
    ))
  }
  // The claim keeps to the right end of the band; a long subtitle wraps there
  // rather than pushing the title into a narrow column.
  let claim-w = calc.min(width * 0.4, 980 * px)
  let claim = if has(subtitle) {
    block(width: claim-w, align(right, txt(ctx, "subtitle", ctx.ty.subtitle, 1.5, subtitle, fill: th.muted)))
  } else { none }
  grid(
    columns: if claim != none { (1fr, claim-w) } else { (1fr,) },
    column-gutter: 56 * px,
    align: bottom,
    stack(spacing: 9 * px, ..lead),
    ..if claim != none { (claim,) } else { () },
  )
  v(13 * px)
  if is-editorial(ctx) { line(length: 100%, stroke: 1 * px + th.edge) } else {
    divider-line(ctx, 100%, height: 2 * px, faded: true)
  }
  v(14 * px)
}

// Wide pages have the height of a 16:9 page but twice the width, so a body
// laid out at its natural size leaves the lower half of the canvas empty.
// Card layouts allow the fitted factor to grow past 1 on wide aspects: fonts,
// paddings and gaps scale together until the page is filled, and `fit-height`
// still shrinks a dense page back. 16:9 keeps the original cap of 1 so its
// geometry does not change.
#let wide-fit-max = 1.5

#let fit-page(ctx, width, height, build, center: true) = fit-height(
  width,
  height,
  build,
  slide-index: ctx.index,
  center: center,
  max: if aspect-of(ctx) == "ratio_16x9" { 1 } else { wide-fit-max },
)

// The standard content page: header on top, optional footnote at the bottom,
// and `body(width, height)` laid out in exactly the space left between them.
//
// On 32:9 / 48:9 the header becomes a full-width band (`wide-header`) instead
// of the 16:9 title + label bar, and `body` gets the whole width and full
// height beneath it. `lead: false` keeps the 16:9 header on wide pages for
// layouts that already split the page themselves (e.g. media).
// One-line takeaway at the foot of a content page: a tinted band with a tone
// rule on the left, so every page can state its point the way a briefing does.
// Optional — pages without a takeaway render exactly as before.
#let takeaway-band(ctx, value) = {
  let th = ctx.theme
  block(
    width: 100%,
    fill: th.primary.transparentize(93%),
    stroke: (left: 3 * px + th.primary, rest: 1 * px + th.edge),
    radius: if is-glass(ctx) { 8 * px } else { 3 * px },
    inset: (x: 16 * px, y: 6 * px),
    txt(ctx, "body", ctx.ty.body * 0.92, 1.35, value, fill: th.ink),
  )
}

#let content-page(ctx, slide, body, footer: none, footer-gap: 16, subtitle-gap: 8, gap-after-header: 0, lead: true) = layout(size => {
  let aspect = aspect-of(ctx)
  let takeaway = slide.at("takeaway", default: none)
  let take = if takeaway != none and str(takeaway).trim() != "" {
    takeaway-band(ctx, str(takeaway))
  } else { none }
  let foot = footnote-line(ctx, footer, gap: footer-gap)
  // The takeaway and the footnote form one bottom band. It is placed at the
  // page bottom instead of flowing after the body: a body that measures a few
  // pixels too tall used to push the footnote onto a second page, which a
  // slide can never have. The whole page is a fixed-height block so `place`
  // anchors to the page and not to the content's own height.
  let bottom-band = stack(spacing: 8 * px, ..if take != none { (take,) } else { () }, ..if foot != none {
    (foot,)
  } else { () })
  let has-bottom = take != none or foot != none
  let bottom-h = if has-bottom {
    measure(block(width: size.width, bottom-band)).height
  } else { 0pt }
  let body-h = size.height - bottom-h - gap-after-header * px
  let header = if lead and aspect != "ratio_16x9" {
    block(width: size.width, wide-header(ctx, slide, size.width))
  } else {
    section-num(ctx, slide.at("section", default: none))
    block(width: size.width, slide-header(ctx, slide, subtitle-gap: subtitle-gap))
  }
  block(width: size.width, height: size.height, {
    header
    v(gap-after-header * px)
    block(width: size.width, height: body-h - measure(header).height, body(
      size.width,
      body-h - measure(header).height,
    ))
    if has-bottom {
      place(bottom + left, block(width: size.width, bottom-band))
    }
  })
})

// Paper card used by `.glass-card` under this theme.
#let paper-card(ctx, body, inset: 0pt, stroke: auto, fill: auto, radius: auto, width: 100%, ..args) = block(
  width: width,
  inset: inset,
  radius: if radius == auto { ctx.theme.radius.card * px } else { radius },
  fill: if fill == auto { ctx.theme.paper } else { fill },
  stroke: if stroke == auto {
    if is-editorial(ctx) { (top: 1 * px + ctx.theme.edge) } else { 1 * px + ctx.theme.edge }
  } else { stroke },
  ..args,
  body,
)

// `--notes-rule` card background: a faint 1px line in every 32px step,
// counted from the bottom edge like the CSS `repeating-linear-gradient(0deg)`.
#let rule-lines(ctx, width, height) = {
  for i in range(1, calc.floor(height / (32 * px)) + 1) {
    place(top + left, dy: height - (i * 32 - 0.5) * px, line(length: width, stroke: 1 * px + ctx.theme.rule))
  }
}

// A card of known size: optional ruled background (when the theme's
// `deco.ruled` is on), `body` padded by `inset` (a dictionary of `pad`
// arguments). Explicit sizes let rows share heights.
#let sheet(ctx, width, height, body, inset: (:), fill: auto, stroke: auto, radius: auto, ruled: false) = block(
  width: width,
  height: height,
  fill: if fill == auto { ctx.theme.paper } else { fill },
  stroke: if stroke == auto { 1 * px + ctx.theme.edge } else { stroke },
  radius: if radius == auto { ctx.theme.radius.sheet * px } else { radius },
  clip: true,
  {
    if ruled and ctx.theme.deco.ruled { rule-lines(ctx, width, height) }
    pad(..inset, body)
  },
)

// `StepNumber` / `.split-left-step`: a stamped square. The theme's
// `deco.stamp` picks the frame: "double" is light-notes' 3px double border
// (two 1px strokes with a 1px gap), "single" a plain 1px frame.
#let step-stamp(ctx, value, size: 48, f: 1, text-size: auto, border: auto, tracking: 0em, radius: 3, digit: auto) = {
  let s = size * px * f
  let color = if border == auto { ctx.theme.tones.neutral.border } else { border }
  // StepNumber's digit is `--primary-light`; `.split-left-step`'s is `--primary`.
  let digit-fill = if digit == auto { ctx.theme.primary } else { digit }
  let digit = align(center + horizon, txt(
    ctx,
    "number",
    (if text-size == auto { ctx.ty.body } else { text-size }) * f,
    1.2,
    str(value),
    fill: digit-fill,
    tracking: tracking,
  ))
  if ctx.theme.deco.stamp == "single" {
    // Terminal `.split-left-step`: a filled pill (neutral bg) with a 1px frame.
    box(width: s, height: s, fill: ctx.theme.tones.neutral.bg, stroke: 1 * px + color, radius: radius * px, digit)
  } else {
    box(width: s, height: s, fill: ctx.theme.paper, stroke: 1 * px + color, radius: radius * px, inset: 2 * px, box(
      width: 100%,
      height: 100%,
      stroke: 1 * px + color,
      radius: calc.max(radius - 2, 0) * px,
      digit,
    ))
  }
}

// Icon + note sentence bar (`glass-card px-5 py-3 flex items-center gap-3`).
#let note-bar(ctx, icon-name, value, f: 1) = paper-card(
  ctx,
  inset: (x: 20 * px, y: 12 * px * f),
  grid(
    columns: (auto, 1fr),
    column-gutter: 12 * px,
    align: horizon,
    icon(icon-name, ctx.theme.primary, ctx.ty.icon-xl * f),
    txt(ctx, "body", ctx.ty.note * f, 1.5, rich(value, emphasis: ctx.theme.primary)),
  ),
)

// Fallback page for kinds that have no Typst layout yet: keeps the deck
// complete and makes the gap visible instead of silently dropping the slide.
#let unsupported-page(ctx, slide) = content-page(ctx, slide, (w, h) => align(center + horizon, block(
  width: 70%,
  inset: 24 * px,
  stroke: (paint: ctx.theme.edge, thickness: 1 * px, dash: "dashed"),
  radius: 4 * px,
  align(center, {
    txt(ctx, "caption", ctx.ty.meta, 1.5, "Typst 版式尚未实现", fill: ctx.theme.muted)
    txt(ctx, "code", ctx.ty.body, 1.5, "kind: " + str(slide.at("kind", default: slide.at("layout", default: "?"))))
  }),
)))
