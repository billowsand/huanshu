// Element: chart — a chart card: title, natively drawn plot, source caption.
// The plot itself lives in `lib/chart.typ`; this element owns the card chrome
// and the "chart missing / unreadable" placeholder.
//
//   el.chart   : ChartSpec (type, title, data, encoding, series, source …)
//   el.caption : optional caption override (reserved; the source badge is
//                derived from el.chart.source today)
//
// `f` is the page fit factor supplied by the frame during the transition to
// slot-level fitting.

#import "../lib/components.typ": *
#import "../lib/media.typ" as media-lib
#import "../lib/chart.typ": as-text, chart-plot, chart-read

// Shown when there is no chart or its data cannot be drawn (`chart-read`).
#let placeholder(ctx, w, h, label, detail: none) = media-lib.placeholder(
  ctx,
  w,
  h,
  label,
  detail: detail,
  icon-name: "i-carbon:chart-line-smooth",
  icon-ratio: 0.3,
  radius: ctx.theme.radius.card * px,
)

// `figcaption` under the chart: source badge, mirroring chartSourceLabel() in
// chartOptions.ts. `source` is an internal enum and is never shown verbatim.
// `.slide-text-caption` size; the notes theme colors caption text with the ink
// (measured), the other themes keep `.cf-caption`'s --text-muted.
#let source-caption(ctx, chart, f) = {
  let th = ctx.theme
  let source = chart.at("source", default: none)
  let note = chart.at("source_note", default: none)
  let text = if source == "llm_generated" {
    "⚠ 示例数据"
  } else if has(note) and as-text(note).trim() != "" {
    "数据来源：" + as-text(note).trim()
  } else if source == "tool" {
    "数据来源：工具生成"
  } else {
    "数据来源：文档"
  }
  let ink = if ctx.theme.family == "notes" { th.ink } else { th.muted }
  txt(ctx, "caption", ctx.ty.caption * f, 1.5, text, fill: ink)
}

#let render(ctx, el, width, height, f: 1) = {
  let th = ctx.theme
  let data = if type(el) == dictionary { el } else { (:) }
  let chart = data.at("chart", default: none)
  if type(chart) != dictionary {
    return placeholder(ctx, width, height, "图表待补充", detail: "缺少 chart 字段")
  }
  let spec = chart-read(chart)
  let card-pad = 20 * px // `p-5`
  // Card chrome, measured on the Vue page: title `mb-2`; caption `mt-2`, then a
  // 1px top border and `pt-2` (the stroke takes no layout space here, so it is
  // folded into the inset).
  let title-gap = 8
  let caption-gap = 8
  let rule-pad = 1 + 8
  // Ink, like focus_example's example title: the template's `text="var(--primary)"`
  // attribute does not take effect on screen (measured in all five themes).
  let title = txt(ctx, "title", ctx.ty.card-title * f, 1.3, as-text(chart.at("title", default: "")))
  let caption = source-caption(ctx, chart, f)
  let title-h = measure(block(width: width - 2 * card-pad, title)).height
  let caption-h = measure(block(width: width - 2 * card-pad, caption)).height
  let inner-w = width - 2 * card-pad
  let inner-h = height - 2 * card-pad - title-h - caption-h - (title-gap + caption-gap + rule-pad) * px * f
  // Data that cannot be drawn shows the placeholder with the reason, never a
  // compile error: one bad chart must not fail the export or the thumbnails.
  let plot = if spec.ok {
    chart-plot(ctx, spec, inner-w, inner-h)
  } else {
    placeholder(ctx, inner-w, inner-h, "图表待补充", detail: spec.reason)
  }
  block(
    width: width,
    height: height,
    // `.glass-card` under each theme: the paper color (measured), not the sheet tint.
    fill: th.paper,
    stroke: if is-editorial(ctx) { (left: 1 * px + th.edge) } else { 1 * px + th.edge },
    radius: th.radius.card * px,
    clip: true,
    pad(
      card-pad,
      {
        title
        v(title-gap * px * f)
        box(width: inner-w, height: inner-h, plot)
        v(caption-gap * px * f)
        block(
          width: 100%,
          stroke: (top: 1 * px + th.edge),
          inset: (top: rule-pad * px * f),
          caption,
        )
      },
    ),
  )
}
