use crate::assets::AssetCatalog;
use crate::config::GenerationConfig;
use crate::icon::IconIndex;
use crate::input::ParsedDocument;
use crate::lmstudio::LmStudioClient;
use crate::types::*;
use crate::validate::validate_blueprints;
use anyhow::Result;
use std::path::Path;

use crate::generator::utils::{
    clean_model_text, format_issue_block, infer_asset_from_text, write_debug,
};

/// Overwrite the slide's chapter number with the one derived from the document structure.
/// The LLM is not told the real chapter, so whatever it wrote (often a value copied from the
/// schema example, or the page index) must not survive.
pub fn stamp_section_number(slide: &mut SlideBlueprint, page: &PagePlan) {
    if crate::editor_schema::editor_schema()
        .kind(slide.kind.as_str())
        .is_some_and(|entry| entry.fields.iter().any(|field| field == "section"))
    {
        if let Some(number) = &page.section_number {
            slide.section = Some(number.clone());
        }
    } else {
        slide.section = None;
    }
}

#[cfg(test)]
mod section_intro_tests {
    use super::*;

    #[test]
    fn section_intro_preserves_supported_card_counts() {
        for (aspect, limit) in [("ratio_16x9", 6), ("ratio_32x9", 8), ("ratio_48x9", 12)] {
            for count in 2..=limit + 1 {
                let cards: Vec<_> = (0..count)
                    .map(|i| serde_json::json!({"title": format!("子主题{}", i + 1), "body": "简短说明"}))
                    .collect();
                let mut slide: SlideBlueprint = serde_json::from_value(serde_json::json!({
                    "kind": "section_intro", "title": "章节标题", "aspect_ratio": aspect, "cards": cards,
                })).unwrap();
                apply_component_defaults(&mut slide);
                assert_eq!(slide.cards.len(), count.min(limit));
                assert_eq!(
                    slide.cards.last().unwrap().title,
                    format!("子主题{}", count.min(limit))
                );
            }
        }
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;

    fn page_with_asset(asset: Option<&str>) -> PagePlan {
        PagePlan {
            page_id: "1".to_string(),
            section_title: "章节".to_string(),
            subsection_title: None,
            page_title: "核心能力".to_string(),
            objective: String::new(),
            key_points: vec!["一".to_string()],
            takeaway: None,
            content_shape: Some("summary".to_string()),
            layout_intent: None,
            visual_need: Some("image_required".to_string()),
            object_count: Some("single".to_string()),
            argument_mode: Some("summary".to_string()),
            density: Some("low".to_string()),
            source_excerpt: None,
            preferred_assets: asset.into_iter().map(str::to_string).collect(),
            page_role: Some("content".to_string()),
            section_number: Some("01".to_string()),
            chart: None,
            table: None,
            quote: None,
            images: Vec::new(),
        }
    }

    fn spotlight_slide() -> SlideBlueprint {
        serde_json::from_value(serde_json::json!({
            "kind": "spotlight",
            "title": "核心能力",
            "panels": [{"title": "说明", "body": "内容"}],
        }))
        .unwrap()
    }

    #[test]
    fn a_spotlight_page_takes_the_asset_the_plan_picked() {
        let mut slide = spotlight_slide();
        slide.placeholder = Some("图片待补充".to_string());
        ensure_image_from_page_plan(&mut slide, &page_with_asset(Some("media:12")));
        assert_eq!(slide.image.as_deref(), Some("media:12"));
        assert!(slide.placeholder.is_none());
    }

    #[test]
    fn an_image_the_model_already_chose_is_left_alone() {
        let mut slide = spotlight_slide();
        slide.image = Some("figure/arch.png".to_string());
        ensure_image_from_page_plan(&mut slide, &page_with_asset(Some("media:12")));
        assert_eq!(slide.image.as_deref(), Some("figure/arch.png"));
    }

    #[test]
    fn pages_without_an_asset_or_of_another_kind_are_untouched() {
        let mut empty = spotlight_slide();
        ensure_image_from_page_plan(&mut empty, &page_with_asset(None));
        assert!(empty.image.is_none());

        let mut other: SlideBlueprint = serde_json::from_value(serde_json::json!({
            "kind": "feature_grid",
            "title": "核心能力",
            "cards": [{"title": "一", "body": "内容"}],
        }))
        .unwrap();
        ensure_image_from_page_plan(&mut other, &page_with_asset(Some("media:12")));
        assert!(other.image.is_none());
    }
}

/// Build a minimal valid slide deterministically from a PagePlan.
/// Used as a last-resort fallback when all LLM repair rounds fail.
///
/// Uses `planning::fallback_kind`, i.e. the best signal-based kind that the
/// `layout_rules` eligibility table allows for this page and aspect ratio. Required
/// fields for each kind are guaranteed by the `apply_component_defaults` call in the
/// caller; this function only pre-fills the five kinds it can meaningfully populate
/// from key_points (SectionIntro, FeatureGrid, OutcomeGrid, SectionList, StepFlow).
pub fn make_fallback_slide(
    page: &PagePlan,
    layout: Option<&LayoutPlan>,
    aspect_ratio: AspectRatio,
) -> SlideBlueprint {
    use crate::generator::planning::fallback_kind;
    // Deliberately ignore the layout plan's kind — it's the one that failed.
    let _ = layout;
    let kind = fallback_kind(page, aspect_ratio);

    // Build minimal cards / list_items from key_points
    let key_points = &page.key_points;

    let cards: Vec<crate::types::GridCard> = key_points
        .iter()
        .take(if kind == SlideKind::SectionIntro {
            6
        } else {
            4
        })
        .map(|kp| crate::types::GridCard {
            title: kp.clone(),
            tone: None,
            icon: None,
            subtitle: None,
            body: Some(kp.clone()),
            items: Vec::new(),
            conclusion: None,
            footer_tag: None,
            footer_tone: None,
            risk: None,
            tag: None,
        })
        .collect();

    let list_items: Vec<crate::types::ListItem> = key_points
        .iter()
        .enumerate()
        .take(4)
        .map(|(i, kp)| crate::types::ListItem {
            step: Some(format!("{:02}", i + 1)),
            icon: None,
            title: kp.clone(),
            body: kp.clone(),
        })
        .collect();

    SlideBlueprint {
        stats: Vec::new(),
        takeaway: None,
        layers_title: None,
        summary: None,
        ranking_title: None,
        kind: kind.clone(),
        aspect_ratio: Some(aspect_ratio),
        // Chapter number, not page_id (the global page index).
        section: if crate::editor_schema::editor_schema()
            .kind(kind.as_str())
            .is_some_and(|entry| entry.fields.iter().any(|field| field == "section"))
        {
            page.section_number.clone()
        } else {
            None
        },
        title: page.page_title.clone(),
        subtitle: None,
        badge: None,
        accent: None,
        note: None,
        label: None,
        label_tone: None,
        image: None,
        images: Vec::new(),
        media_layout: None,
        media_items: Vec::new(),
        // A chart/table page is forced to its focus kind, so its fallback still shows the data.
        chart: if kind == SlideKind::ChartFocus {
            page.chart.clone()
        } else {
            None
        },
        table: if kind == SlideKind::TableFocus {
            page.table.clone()
        } else {
            None
        },
        quote: if kind == SlideKind::QuoteFocus {
            page.quote.clone()
        } else {
            None
        },
        placeholder: None,
        side_width: None,
        badges: Vec::new(),
        overview_items: Vec::new(),
        cards: match kind {
            SlideKind::SectionIntro
            | SlideKind::FeatureGrid
            | SlideKind::OutcomeGrid
            | SlideKind::IssueStack => cards,
            _ => Vec::new(),
        },
        panels: Vec::new(),
        left_items: Vec::new(),
        layers: Vec::new(),
        list_items: match kind {
            SlideKind::SectionList => list_items.clone(),
            _ => Vec::new(),
        },
        points: match kind {
            SlideKind::ChartFocus | SlideKind::TableFocus | SlideKind::QuoteFocus => list_items
                .into_iter()
                .map(|mut point| {
                    point.step = None;
                    point
                })
                .collect(),
            _ => Vec::new(),
        },
        ranking: Vec::new(),
        center_items: Vec::new(),
        footer: None,
        example_title: None,
        example_body: None,
        timeline_events: Vec::new(),
        steps: match kind {
            SlideKind::StepFlow => key_points
                .iter()
                .take(4)
                .map(|kp| crate::types::StepItem {
                    title: kp.clone(),
                    body: Some(kp.clone()),
                    icon: None,
                    tone: None,
                })
                .collect(),
            _ => Vec::new(),
        },
        phases: Vec::new(),
        direction: None,
        compare_data: None,
        swot_data: None,
    }
}

pub fn normalize_lengths(slide: &mut SlideBlueprint) {
    use crate::generator::utils::summarize;

    // 宽屏每一栏都比 16:9 宽，正文、图注、层级说明能写得更长；16:9 逐字不变。
    // 这几个上限必须比提示词要求的「2-3 句（60-110 字）」大，否则生成的内容会被
    // 悄悄截成省略号。
    let wide = slide
        .aspect_ratio
        .map(AspectRatio::wide_factor)
        .unwrap_or(1);
    let cap = |base: usize, per_block: usize| base + per_block * (wide - 1);

    slide.title = summarize(&clean_model_text(&slide.title), cap(28, 12));
    // 副标题是标题下的一行话：超长时在标点处收住，不甩一个省略号。
    slide.subtitle = slide
        .subtitle
        .as_ref()
        .map(|v| cut_at_clause(&clean_model_text(v), cap(36, 24)));
    // `accent` 是 center_grid 的第二行标题（展示文字），不是色调。模型偶尔把 tone 名
    // （"blue"）写进来，会在页面上多出一行 "blue"，这里直接丢掉。
    slide.accent = slide
        .accent
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), cap(20, 8)))
        .filter(|v| !is_tone_word(v));
    slide.note = slide
        .note
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), cap(110, 40)));
    slide.label = slide
        .label
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), 20));
    slide.placeholder = slide
        .placeholder
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), 28))
        .filter(|v| !v.trim().is_empty());
    slide.footer = slide
        .footer
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), cap(80, 30)));
    slide.example_title = slide
        .example_title
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), 20));
    slide.example_body = slide
        .example_body
        .as_ref()
        .map(|v| summarize(&clean_model_text(v), cap(80, 20)));
    if let Some(swot) = &mut slide.swot_data {
        swot.strategy = swot
            .strategy
            .as_ref()
            .map(|v| summarize(&clean_model_text(v), cap(64, 16)));
        for quadrant in &mut swot.quadrants {
            quadrant.title = summarize(&clean_model_text(&quadrant.title), 20);
            quadrant.summary = quadrant
                .summary
                .as_ref()
                .map(|v| summarize(&clean_model_text(v), cap(32, 28)));
            for item in &mut quadrant.items {
                *item = summarize(&clean_model_text(item), cap(22, 22));
            }
        }
    }

    for card in &mut slide.cards {
        card.title = summarize(&clean_model_text(&card.title), cap(18, 16));
        card.subtitle = card
            .subtitle
            .as_ref()
            .map(|v| summarize(&clean_model_text(v), cap(24, 8)));
        card.body = card
            .body
            .as_ref()
            .map(|v| summarize(&clean_model_text(v), cap(72, 60)));
        card.conclusion = card
            .conclusion
            .as_ref()
            .map(|v| summarize(&clean_model_text(v), cap(20, 10)));
        for item in &mut card.items {
            *item = summarize(&clean_model_text(item), cap(24, 8));
        }
    }
    for panel in &mut slide.panels {
        panel.title = summarize(&clean_model_text(&panel.title), 16);
        panel.body = panel
            .body
            .as_ref()
            .map(|v| summarize(&clean_model_text(v), 88));
        for item in &mut panel.items {
            *item = summarize(&clean_model_text(item), 22);
        }
    }
    for item in slide
        .list_items
        .iter_mut()
        .chain(slide.left_items.iter_mut())
        .chain(slide.points.iter_mut())
    {
        item.title = summarize(&clean_model_text(&item.title), cap(18, 12));
        item.body = summarize(&clean_model_text(&item.body), cap(70, 60));
    }
    for item in &mut slide.center_items {
        item.title = summarize(&clean_model_text(&item.title), 16);
        item.desc = summarize(&clean_model_text(&item.desc), cap(24, 72));
    }
    for layer in &mut slide.layers {
        layer.title = summarize(&clean_model_text(&layer.title), cap(16, 8));
        layer.meta = cut_at_clause(&clean_model_text(&layer.meta), cap(36, 44));
    }

    clean_remaining_text(slide);
}

/// 上面只对有长度预算的字段做了「清洗 + 截断」；其余用户可见文本字段同样可能带
/// Markdown 残留（`**`、`- `、换行列表），这里只清洗、不截断，避免改变既有版式行为。
fn clean_remaining_text(slide: &mut SlideBlueprint) {
    fn clean(text: &mut String) {
        *text = clean_model_text(text);
    }
    fn clean_opt(text: &mut Option<String>) {
        if let Some(value) = text {
            clean(value);
        }
    }

    clean_opt(&mut slide.badge);
    clean_opt(&mut slide.accent);
    slide.badges.iter_mut().for_each(clean);
    for item in &mut slide.overview_items {
        clean(&mut item.title);
        clean(&mut item.desc);
    }
    for card in &mut slide.cards {
        clean_opt(&mut card.footer_tag);
        clean_opt(&mut card.risk);
        clean_opt(&mut card.tag);
    }
    for panel in &mut slide.panels {
        clean_opt(&mut panel.highlight);
    }
    for item in &mut slide.ranking {
        clean(&mut item.label);
        clean(&mut item.meta);
    }
    for event in &mut slide.timeline_events {
        clean(&mut event.date);
        clean(&mut event.title);
        clean(&mut event.body);
    }
    for step in &mut slide.steps {
        clean(&mut step.title);
        clean_opt(&mut step.body);
    }
    for phase in &mut slide.phases {
        clean(&mut phase.phase);
        clean(&mut phase.title);
        clean_opt(&mut phase.highlight);
        for step in &mut phase.steps {
            clean(&mut step.label);
            clean_opt(&mut step.desc);
        }
    }
    if let Some(compare) = &mut slide.compare_data {
        for side in [&mut compare.left, &mut compare.right] {
            clean(&mut side.title);
            clean_opt(&mut side.conclusion);
            for item in &mut side.items {
                clean(&mut item.label);
                clean_opt(&mut item.desc);
            }
        }
    }
}

pub fn normalize_tones(slide: &mut SlideBlueprint) {
    for tone in slide
        .cards
        .iter_mut()
        .filter_map(|x| x.tone.as_mut())
        .chain(slide.panels.iter_mut().filter_map(|x| x.tone.as_mut()))
        .chain(slide.layers.iter_mut().filter_map(|x| x.tone.as_mut()))
        .chain(
            slide
                .center_items
                .iter_mut()
                .filter_map(|x| x.tone.as_mut()),
        )
        .chain(
            slide
                .swot_data
                .iter_mut()
                .flat_map(|data| data.quadrants.iter_mut())
                .filter_map(|x| x.tone.as_mut()),
        )
        .chain(slide.steps.iter_mut().filter_map(|x| x.tone.as_mut()))
        .chain(slide.phases.iter_mut().filter_map(|x| x.tone.as_mut()))
        .chain(
            slide
                .timeline_events
                .iter_mut()
                .filter_map(|x| x.tone.as_mut()),
        )
        .chain(
            slide
                .compare_data
                .iter_mut()
                .flat_map(|c| [c.left.tone.as_mut(), c.right.tone.as_mut()])
                .flatten(),
        )
    {
        if !matches!(tone.as_str(), "amber" | "blue" | "green" | "red") {
            *tone = "amber".to_string();
        }
    }
}

pub fn repair_assets(slide: &mut SlideBlueprint, assets: &AssetCatalog) {
    if let Some(image) = slide.image.as_ref() {
        let image_path = std::path::Path::new(image);
        let is_media_ref = image
            .strip_prefix("media:")
            .and_then(|id| id.parse::<i64>().ok())
            .is_some();
        if !assets.contains(image)
            && !is_media_ref
            && !(image_path.is_absolute() && image_path.exists())
        {
            slide.image = infer_asset_from_text(
                &slide.title,
                slide.note.as_deref().unwrap_or(""),
                assets.refs(),
            );
        }
    }
    if slide.image.is_none() && !slide.images.is_empty() {
        slide.images.retain(|img| {
            let path = std::path::Path::new(img);
            let is_media_ref = img
                .strip_prefix("media:")
                .and_then(|id| id.parse::<i64>().ok())
                .is_some();
            assets.contains(img) || is_media_ref || (path.is_absolute() && path.exists())
        });
    }
    if slide.kind == SlideKind::Spotlight && slide.image.is_none() && slide.images.is_empty() {
        slide
            .placeholder
            .get_or_insert_with(|| "图片待补充".to_string());
    }
}

/// A `spotlight` page that ended up without an image — the model left it empty, or repair
/// dropped a reference it had invented — can still use the asset the page plan picked
/// during enrichment. Prefers rendering the image over an empty frame.
pub fn ensure_image_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if slide.kind != SlideKind::Spotlight || slide.image.is_some() || !slide.images.is_empty() {
        return;
    }
    let Some(reference) = page.preferred_assets.first() else {
        return;
    };
    slide.image = Some(reference.clone());
    // The frame is filled now, so the "image pending" hint is no longer needed.
    slide.placeholder = None;
}

/// chart_focus 页的图表来自 markdown 的 ```chart 围栏（page plan 附带），模型只负责解读。
/// 数据以文档为准：无论模型漏掉、改写还是编造了 chart，都用 page plan 的原值覆盖。
/// 必须在校验之前调用（生成后、每轮 repair 后），否则缺 chart 会触发 repair，
/// 最后一轮换模板把图丢掉。
/// 页面计划里的一句落点，投影到蓝图，供页面底部的结论带使用。
/// 模型自己写了 `takeaway` 就保留；没有则用计划里的那一条（enrich 已经按页写过）。
pub fn ensure_takeaway_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if slide
        .takeaway
        .as_deref()
        .map(str::trim)
        .is_some_and(|value| !value.is_empty())
    {
        return;
    }
    if let Some(takeaway) = page.takeaway.as_deref().map(str::trim) {
        if !takeaway.is_empty() {
            slide.takeaway = Some(takeaway.to_string());
        }
    }
}

pub fn ensure_chart_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if slide.kind != SlideKind::ChartFocus {
        return;
    }
    if let Some(chart) = page.chart.clone() {
        slide.chart = Some(chart);
    }
}

/// table_focus 页的表格来自 markdown 的 GFM 管道表（page plan 附带），模型只负责解读。
/// 数据以文档为准：无论模型漏掉、改写还是编造了 table，都用 page plan 的原值覆盖；
/// 若模型在 repair 里换了模板，这里把 kind 拉回 `table_focus`——只有它渲染表格。
/// 必须在校验之前调用（生成后、每轮 repair 后），否则缺表会触发 repair，
/// 最后一轮换模板把表丢掉。
pub fn ensure_table_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if let Some(table) = page.table.clone() {
        slide.kind = SlideKind::TableFocus;
        slide.table = Some(table);
    }
}

/// quote_focus 页的引文来自 markdown 引用块（page plan 附带），模型只负责解读。
/// 与表格相同：无论模型漏掉、改写还是编造了 quote，都用 page plan 的原值覆盖；
/// 若模型在 repair 里换了模板，这里把 kind 拉回 `quote_focus`——只有它渲染引文。
pub fn ensure_quote_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if let Some(quote) = page.quote.clone() {
        slide.kind = SlideKind::QuoteFocus;
        slide.quote = Some(quote);
    }
}

/// 把文稿里本页的配图挂成 `media_items`，并按图片像素尺寸选构图。
///
/// 图片是用户数据，模型看不到也不需要抄：版式在规划阶段已强制为 `media`，这里在每轮
/// 规范化和修复之后覆盖回页面计划里的图，避免 repair 换模板时静默丢图。
pub fn ensure_media_from_page_plan(slide: &mut SlideBlueprint, page: &PagePlan) {
    if slide.kind != SlideKind::Media || page.images.is_empty() {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    let items: Vec<crate::types::MediaItem> = page
        .images
        .iter()
        .filter(|image| !image.reference.trim().is_empty())
        .filter(|image| seen.insert(image.reference.trim().to_string()))
        .take(crate::media_placement::MAX_MEDIA_PER_PAGE)
        .map(|image| crate::types::MediaItem {
            reference: image.reference.trim().to_string(),
            caption: image.caption.as_deref().and_then(short_caption),
        })
        .collect();
    if items.is_empty() {
        return;
    }
    slide.media_items = items;

    let geometry: Vec<crate::media_placement::ImageSize> = page
        .images
        .iter()
        .filter_map(|image| match (image.width, image.height) {
            (Some(width), Some(height)) => {
                Some(crate::media_placement::ImageSize::new(width, height))
            }
            _ => None,
        })
        .collect();
    let text_chars: usize = slide
        .points
        .iter()
        .map(|point| point.title.chars().count() + point.body.chars().count())
        .sum();
    let aspect = slide.aspect_ratio.unwrap_or(AspectRatio::Ratio16x9);
    let page_index = page.page_id.parse::<usize>().unwrap_or(0);
    let layout = crate::media_placement::choose_layout(&geometry, text_chars, aspect, page_index);
    slide.media_layout = Some(layout.to_string());
}

/// 图注：去掉来源括注、在标点处断开、最多 40 字——幻灯片图注是标签，不是说明段落。
/// 不用省略号：未闭合的括注直接丢掉。
fn cut_at_clause(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let head: String = text.chars().take(max_chars).collect();
    let cut = head
        .char_indices()
        .rev()
        .find(|(_, c)| "，。；：、,;:".contains(*c))
        .map(|(index, _)| index)
        .unwrap_or(head.len());
    head[..cut]
        .trim_end_matches(['，', '。', '；', '：', '、', ' '])
        .to_string()
}

fn is_tone_word(value: &str) -> bool {
    const TONES: [&str; 14] = [
        "blue", "green", "amber", "red", "neutral", "primary", "yellow", "purple", "pink", "cyan",
        "teal", "orange", "gray", "grey",
    ];
    let lower = value.trim().to_ascii_lowercase();
    TONES.contains(&lower.as_str())
}

fn short_caption(raw: &str) -> Option<String> {
    let mut text = raw.trim().to_string();
    // 去掉含「来源 / Wikimedia / Commons」的括注（全角/半角都处理）。
    for (open, close) in [('（', '）'), ('(', ')')] {
        let mut start = 0;
        while let Some(begin) = text[start..].find(open).map(|i| i + start) {
            let Some(end) = text[begin..].find(close).map(|i| i + begin) else {
                break;
            };
            let inner = &text[begin + open.len_utf8()..end];
            if inner.contains("来源") || inner.contains("Wikimedia") || inner.contains("Commons")
            {
                text.replace_range(begin..end + close.len_utf8(), "");
                start = begin.min(text.len());
            } else {
                start = (end + close.len_utf8()).min(text.len());
            }
        }
    }
    let text = text
        .trim()
        .trim_end_matches(['。', '；', '，', '.', ';', ',']);
    if text.is_empty() {
        return None;
    }
    let split_at = if text.chars().count() > 40 {
        let head: Vec<char> = text.chars().take(40).collect();
        head.iter()
            .rposition(|c| "，。；：、,;:".contains(*c))
            .map(|index| head[..index].iter().collect::<String>())
            .unwrap_or_else(|| head.iter().collect())
    } else {
        text.to_string()
    };
    let mut short = split_at.trim().to_string();
    // 在括注中间截断时，把没闭合的括注连同后半句一起丢掉（图注不显示残缺的括号）。
    for (open, close) in [('（', '）'), ('(', ')')] {
        if short.matches(open).count() > short.matches(close).count() {
            if let Some(position) = short.rfind(open) {
                short.truncate(position);
            }
        }
    }
    let short = short
        .trim_end_matches(['（', '(', '，', '。', '；', '：', ' '])
        .to_string();
    (!short.is_empty()).then_some(short)
}

pub fn apply_component_defaults(slide: &mut SlideBlueprint) {
    let cols_multiplier = match slide.aspect_ratio {
        Some(AspectRatio::Ratio16x9) => 1,
        Some(AspectRatio::Ratio32x9) => 2, // 4 * 2 = 8 cols max
        Some(AspectRatio::Ratio48x9) => 3, // 4 * 3 = 12 cols max
        None => 1,
    };

    match slide.kind {
        SlideKind::SectionIntro => {
            slide.cards.truncate(if cols_multiplier == 1 {
                6
            } else {
                4 * cols_multiplier
            });
            while slide.cards.len() < 2 {
                let idx = slide.cards.len() + 1;
                slide.cards.push(GridCard {
                    title: format!("子主题{}", idx),
                    tone: Some(match idx {
                        1 => "green".to_string(),
                        2 => "blue".to_string(),
                        3 => "amber".to_string(),
                        _ => "red".to_string(),
                    }),
                    icon: Some(match idx {
                        1 => "i-carbon:roadmap".to_string(),
                        2 => "i-carbon:idea".to_string(),
                        3 => "i-carbon:workflow-automation".to_string(),
                        _ => "i-carbon:arrow-right".to_string(),
                    }),
                    subtitle: None,
                    body: Some("待补充".to_string()),
                    items: Vec::new(),
                    conclusion: None,
                    footer_tag: None,
                    footer_tone: None,
                    risk: None,
                    tag: None,
                });
            }
            if slide
                .badge
                .as_ref()
                .is_none_or(|badge| badge.trim().is_empty())
            {
                slide.badge = Some("章节导览".to_string());
            }
            for (idx, card) in slide.cards.iter_mut().enumerate() {
                if card.body.as_ref().is_none_or(|body| body.trim().is_empty())
                    && card.items.is_empty()
                {
                    card.body = Some("待补充".to_string());
                }
                card.tone.get_or_insert_with(|| match idx {
                    0 => "green".to_string(),
                    1 => "blue".to_string(),
                    2 => "amber".to_string(),
                    _ => "red".to_string(),
                });
                card.icon.get_or_insert_with(|| match idx {
                    0 => "i-carbon:roadmap".to_string(),
                    1 => "i-carbon:idea".to_string(),
                    2 => "i-carbon:workflow-automation".to_string(),
                    _ => "i-carbon:arrow-right".to_string(),
                });
            }
        }
        SlideKind::FeatureGrid => {
            slide.cards.truncate(4 * cols_multiplier);
            if slide.cards.len() < 2 {
                slide.cards.push(GridCard {
                    title: "补充要点".to_string(),
                    tone: Some("blue".to_string()),
                    icon: Some("i-carbon:idea".to_string()),
                    subtitle: None,
                    body: None,
                    items: vec!["待补充".to_string()],
                    conclusion: None,
                    footer_tag: None,
                    footer_tone: Some("blue".to_string()),
                    risk: None,
                    tag: None,
                });
            }
        }
        SlideKind::IssueStack => {
            slide.cards.truncate(4 * cols_multiplier);
            while slide.cards.len() < 2 {
                let idx = slide.cards.len() + 1;
                slide.cards.push(GridCard {
                    title: format!("问题{}", idx),
                    tone: Some(match idx {
                        1 => "blue".to_string(),
                        2 => "green".to_string(),
                        3 => "amber".to_string(),
                        _ => "red".to_string(),
                    }),
                    icon: Some(match idx {
                        1 => "i-carbon:warning-alt".to_string(),
                        2 => "i-carbon:warning-other".to_string(),
                        3 => "i-carbon:data-error".to_string(),
                        _ => "i-carbon:warning".to_string(),
                    }),
                    subtitle: None,
                    body: Some("待补充".to_string()),
                    items: vec!["待补充".to_string()],
                    conclusion: None,
                    footer_tag: None,
                    footer_tone: None,
                    risk: None,
                    tag: None,
                });
            }
            for (idx, card) in slide.cards.iter_mut().enumerate() {
                card.tone.get_or_insert_with(|| match idx {
                    0 => "blue".to_string(),
                    1 => "green".to_string(),
                    2 => "amber".to_string(),
                    _ => "red".to_string(),
                });
                card.icon.get_or_insert_with(|| match idx {
                    0 => "i-carbon:warning-alt".to_string(),
                    1 => "i-carbon:warning-other".to_string(),
                    2 => "i-carbon:data-error".to_string(),
                    _ => "i-carbon:warning".to_string(),
                });
                if card.body.as_ref().is_none_or(|body| body.trim().is_empty()) {
                    card.body = Some("待补充".to_string());
                }
                card.items.retain(|item| !item.trim().is_empty());
                if card.items.is_empty() {
                    card.items.push("待补充".to_string());
                }
                card.items.truncate(4 + 2 * (cols_multiplier - 1));
            }
        }
        SlideKind::Media => {
            slide
                .media_items
                .retain(|item| !item.reference.trim().is_empty());
            slide.media_items.truncate(6);
            if slide
                .media_layout
                .as_deref()
                .is_none_or(|layout| !crate::editor_schema::MEDIA_LAYOUTS.contains(&layout))
            {
                slide.media_layout = Some("auto".to_string());
            }
            slide
                .placeholder
                .get_or_insert_with(|| "还没有插入素材".to_string());
        }
        SlideKind::Spotlight => {
            slide.panels.truncate(3);
            // 侧栏可用高度有限，面板内条目不设上限会把整页顶出画布。
            // 与其他卡片布局的 card.items.truncate(4) 保持同一内容规范。
            for panel in &mut slide.panels {
                panel.items.truncate(4);
            }
            if slide.panels.is_empty() {
                slide.panels.push(SpotlightPanel {
                    title: "核心说明".to_string(),
                    kind: Some("text".to_string()),
                    icon: Some("i-carbon:idea".to_string()),
                    tone: Some("blue".to_string()),
                    body: Some("待补充".to_string()),
                    items: Vec::new(),
                    highlight: None,
                });
            }
        }
        SlideKind::SectionList => {
            slide.list_items.truncate(4 * cols_multiplier);
            fill_empty_section_list_bodies(&mut slide.list_items);
            strengthen_section_list_items(&mut slide.list_items);
            if slide.list_items.len() < 2 {
                slide.list_items.push(ListItem {
                    step: Some("2".to_string()),
                    icon: Some("i-carbon:list-checked".to_string()),
                    title: "补充项".to_string(),
                    body: "待补充".to_string(),
                });
            }
        }
        SlideKind::SplitLayers => {
            strengthen_split_layers(slide);
        }
        SlideKind::FocusExample => {
            if slide.points.is_empty() {
                slide.points.push(ListItem {
                    step: None,
                    icon: Some("i-carbon:idea".to_string()),
                    title: "核心关注点".to_string(),
                    body: "待补充".to_string(),
                });
            }
            if slide
                .example_title
                .as_ref()
                .is_none_or(|title| title.trim().is_empty())
            {
                slide.example_title = Some("示例".to_string());
            }
            if slide
                .example_body
                .as_ref()
                .is_none_or(|body| body.trim().is_empty())
            {
                slide.example_body = Some("待补充".to_string());
            }
            if slide.ranking.is_empty() {
                slide.ranking.push(RankingItem {
                    index: "1.".to_string(),
                    label: "优先处理".to_string(),
                    meta: "待补充".to_string(),
                    muted: false,
                });
            }
        }
        SlideKind::CenterGrid => {
            slide.center_items.truncate(4 * cols_multiplier);
            if slide.center_items.is_empty() {
                slide.center_items.push(CenterItem {
                    title: "关键结论".to_string(),
                    desc: "待补充".to_string(),
                    icon: Some("i-carbon:idea".to_string()),
                    tone: Some("blue".to_string()),
                });
            }
        }
        SlideKind::StatBoard => {
            // 3-4 个数字在 16:9，宽屏可到 6 个：一排 2-3 个大格，越宽越多。
            slide.stats.truncate(3 + cols_multiplier);
            let palette = ["blue", "green", "amber", "red"];
            for (index, stat) in slide.stats.iter_mut().enumerate() {
                stat.value = cut_at_clause(&clean_model_text(&stat.value), 12);
                stat.label = cut_at_clause(&clean_model_text(&stat.label), 26);
                if let Some(unit) = stat.unit.as_deref() {
                    let unit = cut_at_clause(&clean_model_text(unit), 14);
                    stat.unit = if unit.trim().is_empty() {
                        None
                    } else {
                        Some(unit)
                    };
                }
                if let Some(note) = stat.note.as_deref() {
                    let note = cut_at_clause(&clean_model_text(note), 30);
                    stat.note = if note.trim().is_empty() {
                        None
                    } else {
                        Some(note)
                    };
                }
                if stat
                    .tone
                    .as_deref()
                    .map(|tone| !matches!(tone, "amber" | "blue" | "green" | "red"))
                    .unwrap_or(true)
                {
                    stat.tone = Some(palette[index % palette.len()].to_string());
                }
                if stat.icon.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    stat.icon = None;
                }
            }
            // A tile's value must be a figure: an appendix page produced
            // "STO-TR-HFM-E" as a headline number, which is a name, not a stat.
            slide.stats.retain(|stat| {
                !stat.value.trim().is_empty()
                    && !stat.label.trim().is_empty()
                    && stat.value.chars().any(|ch| ch.is_ascii_digit())
            });
            if slide.stats.is_empty() {
                slide.stats.push(crate::types::StatItem {
                    value: "—".to_string(),
                    unit: None,
                    label: "待补充的关键数字".to_string(),
                    note: None,
                    tone: Some("blue".to_string()),
                    icon: None,
                });
            }
        }
        SlideKind::OutcomeGrid => {
            slide.cards.truncate(4 * cols_multiplier);
            if slide.cards.is_empty() {
                slide.cards.push(GridCard {
                    title: "补充成果".to_string(),
                    tone: Some("blue".to_string()),
                    icon: Some("i-carbon:checkmark-filled".to_string()),
                    subtitle: None,
                    body: Some("待补充".to_string()),
                    items: Vec::new(),
                    conclusion: None,
                    footer_tag: None,
                    footer_tone: None,
                    risk: None,
                    tag: Some("成果".to_string()),
                });
            }
            for card in &mut slide.cards {
                card.body.get_or_insert_with(|| "待补充".to_string());
                card.icon
                    .get_or_insert_with(|| "i-carbon:checkmark-filled".to_string());
                card.tag.get_or_insert_with(|| "成果".to_string());
            }
        }
        SlideKind::Timeline => {
            slide
                .timeline_events
                .truncate(6 + 2 * (cols_multiplier - 1));
            let tones = ["amber", "blue", "green", "red", "amber", "blue"];
            for (idx, event) in slide.timeline_events.iter_mut().enumerate() {
                event
                    .tone
                    .get_or_insert_with(|| tones[idx % tones.len()].to_string());
                event
                    .icon
                    .get_or_insert_with(|| "i-carbon:time".to_string());
            }
            if slide.timeline_events.len() < 3 {
                slide.timeline_events.push(TimelineEvent {
                    date: "待补充".to_string(),
                    title: "补充事件".to_string(),
                    body: "待补充".to_string(),
                    tone: Some("blue".to_string()),
                    icon: Some("i-carbon:time".to_string()),
                });
            }
        }
        SlideKind::Swot => {
            let defaults = [
                ("strengths", "优势", "green", "i-carbon:thumbs-up"),
                ("weaknesses", "劣势", "red", "i-carbon:warning-alt"),
                ("opportunities", "机会", "blue", "i-carbon:growth"),
                ("threats", "威胁", "amber", "i-carbon:security"),
            ];
            let swot = slide.swot_data.get_or_insert_with(|| SwotData {
                quadrants: Vec::new(),
                strategy: Some("利用优势抓住机会，同时补强短板并对冲外部威胁。".to_string()),
            });
            swot.quadrants.truncate(4);
            while swot.quadrants.len() < 4 {
                let (key, title, tone, icon) = defaults[swot.quadrants.len()];
                swot.quadrants.push(SwotQuadrant {
                    key: key.to_string(),
                    title: title.to_string(),
                    tone: Some(tone.to_string()),
                    icon: Some(icon.to_string()),
                    items: vec!["待补充".to_string()],
                    summary: Some("待补充".to_string()),
                });
            }
            for (idx, quadrant) in swot.quadrants.iter_mut().enumerate() {
                let (key, title, tone, icon) = defaults[idx];
                if quadrant.key.trim().is_empty() {
                    quadrant.key = key.to_string();
                }
                if quadrant.title.trim().is_empty() {
                    quadrant.title = title.to_string();
                }
                quadrant.tone.get_or_insert_with(|| tone.to_string());
                quadrant.icon.get_or_insert_with(|| icon.to_string());
                quadrant.items.retain(|item| !item.trim().is_empty());
                if quadrant.items.is_empty() {
                    quadrant.items.push("待补充".to_string());
                }
                quadrant.items.truncate(4 + 2 * (cols_multiplier - 1));
                if quadrant
                    .summary
                    .as_ref()
                    .is_none_or(|s| s.trim().is_empty())
                {
                    quadrant.summary = Some("待补充".to_string());
                }
            }
            if swot.strategy.as_ref().is_none_or(|s| s.trim().is_empty()) {
                swot.strategy = Some("利用优势抓住机会，同时补强短板并对冲外部威胁。".to_string());
            }
        }
        SlideKind::StepFlow => {
            slide.steps.truncate(5 + 2 * (cols_multiplier - 1));
            while slide.steps.len() < 2 {
                let idx = slide.steps.len() + 1;
                slide.steps.push(StepItem {
                    title: format!("步骤{}", idx),
                    body: Some("待补充".to_string()),
                    icon: Some("i-carbon:arrow-right".to_string()),
                    tone: Some(if idx % 2 == 0 { "green" } else { "blue" }.to_string()),
                });
            }
            for step in &mut slide.steps {
                step.icon
                    .get_or_insert_with(|| "i-carbon:arrow-right".to_string());
                step.tone.get_or_insert_with(|| "blue".to_string());
            }
        }
        SlideKind::Process => {
            slide.phases.truncate(4 + 2 * (cols_multiplier - 1));
            if slide.phases.is_empty() {
                slide.phases.push(PhaseItem {
                    subtitle: None,
                    phase: "阶段1".to_string(),
                    title: "补充流程".to_string(),
                    icon: Some("i-carbon:idea".to_string()),
                    tone: Some("blue".to_string()),
                    steps: vec![PhaseStep {
                        label: "补充动作".to_string(),
                        desc: Some("待补充".to_string()),
                    }],
                    highlight: Some("待补充".to_string()),
                });
            }
            for (idx, phase) in slide.phases.iter_mut().enumerate() {
                if phase.phase.trim().is_empty() {
                    phase.phase = format!("阶段{}", idx + 1);
                }
                phase
                    .icon
                    .get_or_insert_with(|| "i-carbon:idea".to_string());
                phase.tone.get_or_insert_with(|| match idx {
                    0 => "amber".to_string(),
                    1 => "blue".to_string(),
                    2 => "green".to_string(),
                    _ => "red".to_string(),
                });
                if phase.steps.is_empty() {
                    phase.steps.push(PhaseStep {
                        label: "补充动作".to_string(),
                        desc: Some("待补充".to_string()),
                    });
                }
            }
        }
        SlideKind::Compare => {
            let compare = slide.compare_data.get_or_insert_with(|| CompareData {
                mode: Some("side-by-side".to_string()),
                left: CompareSide {
                    title: "左侧".to_string(),
                    tone: Some("blue".to_string()),
                    icon: Some("i-carbon:checkmark".to_string()),
                    items: vec![CompareItem {
                        label: "待补充".to_string(),
                        desc: Some("待补充".to_string()),
                        highlight: false,
                    }],
                    conclusion: None,
                },
                right: CompareSide {
                    title: "右侧".to_string(),
                    tone: Some("amber".to_string()),
                    icon: Some("i-carbon:close".to_string()),
                    items: vec![CompareItem {
                        label: "待补充".to_string(),
                        desc: Some("待补充".to_string()),
                        highlight: false,
                    }],
                    conclusion: None,
                },
            });
            compare
                .mode
                .get_or_insert_with(|| "side-by-side".to_string());
            compare.left.tone.get_or_insert_with(|| "blue".to_string());
            compare
                .right
                .tone
                .get_or_insert_with(|| "amber".to_string());
            if compare.left.items.is_empty() {
                compare.left.items.push(CompareItem {
                    label: "待补充".to_string(),
                    desc: Some("待补充".to_string()),
                    highlight: false,
                });
            }
            if compare.right.items.is_empty() {
                compare.right.items.push(CompareItem {
                    label: "待补充".to_string(),
                    desc: Some("待补充".to_string()),
                    highlight: false,
                });
            }
        }
        _ => {}
    }
}

pub fn strengthen_section_list_items(items: &mut [ListItem]) {
    for item in items {
        let title = item.title.trim();
        let body = item.body.trim();
        let short_body = body.chars().count() <= 8;
        let no_sentence_end = !body.contains('。') && !body.contains('；') && !body.contains('，');
        if short_body && no_sentence_end {
            item.body = format!("围绕{}，完成{}。", title, body);
        } else if !body.ends_with('。') && !body.ends_with('！') && !body.ends_with('？') {
            item.body.push('。');
        }
    }
}

pub fn fill_empty_section_list_bodies(items: &mut [ListItem]) {
    for item in items {
        if item.body.trim().is_empty() {
            item.body = derive_body_from_title(&item.title);
        }
    }
}

pub fn derive_body_from_title(title: &str) -> String {
    let compact = clean_model_text(title);
    if compact.contains('，') {
        let mut parts = compact.splitn(2, '，');
        let head = parts.next().unwrap_or("").trim();
        let tail = parts.next().unwrap_or("").trim();
        if !head.is_empty() && !tail.is_empty() {
            return format!("围绕{}，重点在于{}。", head, tail);
        }
    }
    if compact.contains('、') && compact.chars().count() > 14 {
        return format!("重点覆盖{}。", compact);
    }
    format!("围绕{}展开具体分析。", compact)
}

pub fn strengthen_split_layers(slide: &mut SlideBlueprint) {
    // The left column has room for one more item per extra 16:9 block.
    let left_limit = 3
        + (slide
            .aspect_ratio
            .unwrap_or(AspectRatio::Ratio16x9)
            .wide_factor()
            - 1);
    if slide.left_items.len() > left_limit {
        slide.left_items.truncate(left_limit);
    }
    if slide.left_items.is_empty() {
        slide.left_items.push(ListItem {
            step: None,
            icon: Some("i-carbon:api".to_string()),
            title: "关键能力".to_string(),
            body: "待补充".to_string(),
        });
    }
    for item in &mut slide.left_items {
        item.icon.get_or_insert_with(|| "i-carbon:api".to_string());
        if item.body.trim().is_empty() {
            item.body = derive_body_from_title(&item.title);
        } else if !item.body.ends_with('。')
            && !item.body.ends_with('！')
            && !item.body.ends_with('？')
        {
            item.body.push('。');
        }
    }

    if slide.layers.len() >= 3 {
        return;
    }

    let inferred = infer_layers_from_split_slide(slide);
    if !inferred.is_empty() {
        slide.layers = inferred;
    }
}

pub fn infer_layers_from_split_slide(slide: &SlideBlueprint) -> Vec<LayerItem> {
    // Derive layer items from left_items when layers are missing.
    // Each left_item becomes one layer; use the item title as layer title
    // and truncate the body to fit the meta field limit (36 chars).
    let tones = ["amber", "blue", "green", "red"];
    slide
        .left_items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            use crate::generator::utils::summarize;
            LayerItem {
                title: summarize(&item.title, 16),
                meta: summarize(&item.body, 36),
                tone: Some(tones[idx % tones.len()].to_string()),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Per-page normalize + repair (for the concurrent per-page pipeline)
// ---------------------------------------------------------------------------

/// Normalize a single blueprint (CPU-only passes + icon fix).
pub async fn normalize_one_blueprint(
    slide: &mut SlideBlueprint,
    embedding_client: &LmStudioClient,
    embedding_model: &str,
    icon_index: &IconIndex,
    assets: &AssetCatalog,
    aspect_ratio: AspectRatio,
) -> Result<()> {
    slide.aspect_ratio = Some(aspect_ratio);
    normalize_lengths(slide);
    normalize_tones(slide);
    repair_assets(slide, assets);
    apply_component_defaults(slide);
    // Fix invalid icons for this single slide
    crate::generator::icons::fix_invalid_icons(
        std::slice::from_mut(slide),
        embedding_client,
        embedding_model,
        icon_index,
    )
    .await?;
    Ok(())
}

/// Validate and repair a single slide until it passes or all rounds are exhausted.
pub async fn repair_one_slide(
    llm_client: &LmStudioClient,
    embedding_client: &LmStudioClient,
    config: &GenerationConfig,
    doc: &ParsedDocument,
    page_plan: &PagePlan,
    layout_plan: &LayoutPlan,
    mut slide: SlideBlueprint,
    icon_index: &IconIndex,
    assets: &AssetCatalog,
    debug_dir: &Path,
    slide_idx: usize,
) -> Result<SlideBlueprint> {
    let max_rounds = config.repair_rounds.max(3);

    for round in 0..max_rounds {
        let issues = validate_blueprints(std::slice::from_ref(&slide), icon_index, assets.refs());
        if issues.is_empty() {
            return Ok(slide);
        }

        let is_last_round = round == max_rounds - 1;

        if is_last_round {
            // Final round: switch kind deterministically and regenerate
            use crate::generator::planning::pick_different_kind;
            let new_kind = pick_different_kind(page_plan, &slide.kind, config.aspect_ratio);
            eprintln!(
                "repair_one_slide: slide {} switching {:?} → {:?}",
                slide_idx + 1,
                slide.kind,
                new_kind
            );

            let mut new_layout = layout_plan.clone();
            new_layout.kind = new_kind.clone();
            let prev_kind_str = format!("{:?}", slide.kind);
            let error_msgs: Vec<String> = issues.iter().map(|i| i.message.clone()).collect();
            let mut slides_vec = vec![slide.clone()];
            match crate::generator::slides::regenerate_slides_at(
                llm_client,
                config,
                doc,
                std::slice::from_ref(page_plan),
                std::slice::from_ref(&new_layout),
                &mut slides_vec,
                &[(0, prev_kind_str, error_msgs)],
                icon_index,
                debug_dir,
                round,
            )
            .await
            {
                Ok(()) => {
                    slide = slides_vec.into_iter().next().unwrap_or_else(|| {
                        make_fallback_slide(page_plan, Some(layout_plan), config.aspect_ratio)
                    });
                }
                Err(e) => eprintln!(
                    "repair_one_slide regen failed for slide {}: {e}",
                    slide_idx + 1
                ),
            }
        } else {
            // Content repairs must use the same pre-deserialization contract gate as
            // initial generation and user-feedback repair, rather than a permissive DTO.
            let feedback = format!(
                "Document title: {}\nPage plan: {}\nLayout plan: {}\nValidation issues:\n{}\nKeep the assigned kind '{}'. Return only the slide, not the page plan or layout metadata.",
                doc.title, serde_json::to_string(page_plan)?, serde_json::to_string(layout_plan)?,
                format_issue_block("issues", &issues), slide.kind.as_str(),
            );
            let mut repair_config = config.clone();
            repair_config.debug_dir = debug_dir.to_path_buf();
            match crate::generator::slides::repair_single_slide(
                &repair_config,
                &slide,
                &feedback,
                Some(icon_index),
            )
            .await
            {
                Ok(repaired) => slide = repaired,
                Err(error) => eprintln!(
                    "repair_one_slide LLM failed for slide {}: {error:#}",
                    slide_idx + 1
                ),
            }
        }

        // Re-normalize after repair
        normalize_one_blueprint(
            &mut slide,
            embedding_client,
            &config.embedding.model,
            icon_index,
            assets,
            config.aspect_ratio,
        )
        .await?;
        ensure_chart_from_page_plan(&mut slide, page_plan);
        ensure_table_from_page_plan(&mut slide, page_plan);
        ensure_quote_from_page_plan(&mut slide, page_plan);
        ensure_media_from_page_plan(&mut slide, page_plan);
    }

    // All rounds exhausted: try deterministic fallback
    let issues = validate_blueprints(std::slice::from_ref(&slide), icon_index, assets.refs());
    if !issues.is_empty() {
        eprintln!(
            "repair_one_slide: slide {} still invalid after {} rounds; using fallback",
            slide_idx + 1,
            max_rounds
        );
        let _ = write_debug(
            debug_dir,
            &format!("04-slide{}-fallback.json", slide_idx + 1),
            &serde_json::to_string_pretty(&serde_json::json!({
                "page_id": page_plan.page_id,
                "assigned_kind": layout_plan.kind,
                "validation_issues": issues.iter().map(|issue| &issue.message).collect::<Vec<_>>(),
                "outcome": "deterministic_fallback",
            }))?,
        );
        slide = make_fallback_slide(page_plan, Some(layout_plan), config.aspect_ratio);
        apply_component_defaults(&mut slide);
        normalize_lengths(&mut slide);
        normalize_tones(&mut slide);
    }

    Ok(slide)
}

#[cfg(test)]
mod wide_caps_tests {
    use super::*;
    use serde_json::json;

    fn slide(value: serde_json::Value) -> SlideBlueprint {
        serde_json::from_value(value).expect("slide blueprint")
    }

    fn cards(count: usize) -> serde_json::Value {
        json!((0..count)
            .map(|i| json!({ "title": format!("卡片 {}", i + 1), "body": "一句说明" }))
            .collect::<Vec<_>>())
    }

    /// 32:9 / 48:9 keep more cards; 16:9 keeps the old cap.
    #[test]
    fn wide_pages_keep_more_cards() {
        for (aspect, expected) in [("ratio_16x9", 4), ("ratio_32x9", 8), ("ratio_48x9", 12)] {
            let mut slide = slide(json!({
                "kind": "feature_grid",
                "title": "测试页",
                "aspect_ratio": aspect,
                "cards": cards(13),
            }));
            apply_component_defaults(&mut slide);
            assert_eq!(slide.cards.len(), expected, "{aspect}");
        }
    }

    /// Linear sequences grow by two slots per extra 16:9 block.
    #[test]
    fn wide_sequences_grow_by_two_slots() {
        for (aspect, steps, events) in [
            ("ratio_16x9", 5, 6),
            ("ratio_32x9", 7, 8),
            ("ratio_48x9", 9, 10),
        ] {
            let mut step_flow = slide(json!({
                "kind": "step_flow",
                "title": "测试页",
                "aspect_ratio": aspect,
                "steps": (0..12).map(|i| json!({ "title": format!("步骤 {}", i + 1) })).collect::<Vec<_>>(),
            }));
            apply_component_defaults(&mut step_flow);
            assert_eq!(step_flow.steps.len(), steps, "{aspect} steps");

            let mut timeline = slide(json!({
                "kind": "timeline",
                "title": "测试页",
                "aspect_ratio": aspect,
                "timeline_events": (0..14).map(|i| json!({ "title": format!("事件 {}", i + 1), "body": "说明", "date": "2026" })).collect::<Vec<_>>(),
            }));
            apply_component_defaults(&mut timeline);
            assert_eq!(timeline.timeline_events.len(), events, "{aspect} events");
        }
    }

    /// The wide length budgets must stay above the prompt's "60-110 chars" ask,
    /// otherwise the model's richer bodies get cut to an ellipsis again.
    #[test]
    fn wide_pages_keep_longer_bodies() {
        let body: String = "这是一句用于验证宽屏正文长度预算的说明文字，".repeat(8);
        let make = |aspect: &str| {
            let mut slide = slide(json!({
                "kind": "feature_grid",
                "title": "测试页",
                "aspect_ratio": aspect,
                "cards": [{ "title": "卡片", "body": body }],
            }));
            normalize_lengths(&mut slide);
            slide.cards[0].body.clone().unwrap_or_default()
        };
        let standard = make("ratio_16x9");
        let wide = make("ratio_32x9");
        let panoramic = make("ratio_48x9");
        assert!(standard.ends_with('…'), "{standard}");
        assert!(
            standard.chars().count() <= 72,
            "{}",
            standard.chars().count()
        );
        assert!(wide.chars().count() > standard.chars().count());
        assert!(wide.chars().count() >= 100, "{}", wide.chars().count());
        assert!(panoramic.chars().count() > wide.chars().count());
    }
}

#[cfg(test)]
mod media_plan_tests {
    use super::*;
    use crate::types::PageImage;

    fn page(images: Vec<PageImage>) -> PagePlan {
        PagePlan {
            page_id: "4".to_string(),
            section_title: "形式变化".to_string(),
            subsection_title: None,
            page_title: "一条被闭合的回路".to_string(),
            objective: String::new(),
            key_points: vec!["一".to_string()],
            takeaway: None,
            content_shape: None,
            layout_intent: None,
            visual_need: Some("text_only".to_string()),
            object_count: None,
            argument_mode: None,
            density: None,
            source_excerpt: None,
            preferred_assets: Vec::new(),
            page_role: Some("content".to_string()),
            section_number: Some("01".to_string()),
            chart: None,
            table: None,
            quote: None,
            images,
        }
    }

    fn image(reference: &str, caption: &str, width: u32, height: u32) -> PageImage {
        PageImage {
            reference: reference.to_string(),
            caption: Some(caption.to_string()),
            width: Some(width),
            height: Some(height),
        }
    }

    fn slide() -> SlideBlueprint {
        serde_json::from_value(serde_json::json!({
            "kind": "media",
            "title": "一条被闭合的回路",
            "aspect_ratio": "ratio_32x9",
            "points": [
                { "title": "看 Reddit 的讨论板块", "body": "这个页面的结构就是实验的入口。" },
                { "title": "再看参与成本", "body": "发帖、投票、转发都只要一次点击。" }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn media_pages_get_their_images_and_a_size_aware_layout() {
        let mut slide = slide();
        let page = page(vec![image(
            "media:12",
            "Reddit 讨论板块真实界面截图（来源：Wikimedia Commons）",
            908,
            1502,
        )]);
        ensure_media_from_page_plan(&mut slide, &page);
        assert_eq!(slide.media_items.len(), 1);
        assert_eq!(slide.media_items[0].reference, "media:12");
        assert_eq!(
            slide.media_items[0].caption.as_deref(),
            Some("Reddit 讨论板块真实界面截图")
        );
        assert_eq!(slide.media_layout.as_deref(), Some("right"));
    }

    #[test]
    fn non_media_pages_are_untouched() {
        let mut slide = slide();
        slide.kind = SlideKind::FeatureGrid;
        ensure_media_from_page_plan(&mut slide, &page(vec![image("media:1", "图", 800, 600)]));
        assert!(slide.media_items.is_empty());
    }

    #[test]
    fn a_tone_word_never_leaks_into_the_accent_line() {
        let mut slide = slide();
        slide.accent = Some("blue".to_string());
        normalize_lengths(&mut slide);
        assert_eq!(slide.accent, None);

        slide.accent = Some("新脑子赢旧脑子".to_string());
        normalize_lengths(&mut slide);
        assert_eq!(slide.accent.as_deref(), Some("新脑子赢旧脑子"));
    }

    #[test]
    fn long_captions_drop_the_unclosed_parenthesis() {
        assert_eq!(
            short_caption("Krebs（2002）整理的原创图（9·11 劫机者关系图，节点按四个劫机小组着色，Mohamed Atta 为中心）"),
            Some("Krebs（2002）整理的原创图".to_string())
        );
        assert_eq!(
            short_caption("Polymarket 竞猜首页真实截图（2026 年 7 月，价格即概率，来源：polymarket.com 首页）"),
            Some("Polymarket 竞猜首页真实截图".to_string())
        );
    }
}

#[cfg(test)]
mod table_plan_tests {
    use super::*;
    use serde_json::json;

    fn page() -> PagePlan {
        serde_json::from_value(json!({
            "page_id": "3",
            "section_title": "经营",
            "page_title": "经营数据",
            "objective": "展示表格",
            "key_points": [],
            "table": {
                "columns": ["季度", "交付量"],
                "rows": [["Q1", "12"]],
                "align": ["left", "right"]
            }
        }))
        .expect("page plan")
    }

    #[test]
    fn the_documents_table_overwrites_model_output_and_keeps_the_kind() {
        let mut slide: SlideBlueprint = serde_json::from_value(json!({
            "kind": "feature_grid",
            "title": "经营数据",
            "cards": [{"title": "卡片", "body": "说明"}],
            "table": {"columns": ["伪造"], "rows": [["x"]]}
        }))
        .expect("slide");
        ensure_table_from_page_plan(&mut slide, &page());
        assert_eq!(slide.kind, SlideKind::TableFocus);
        let table = slide.table.expect("the document table is attached");
        assert_eq!(table.columns, vec!["季度", "交付量"]);
        assert_eq!(table.rows, vec![vec!["Q1", "12"]]);
    }

    #[test]
    fn pages_without_a_table_are_untouched() {
        let mut slide: SlideBlueprint = serde_json::from_value(json!({
            "kind": "feature_grid",
            "title": "经营数据",
            "cards": [{"title": "卡片", "body": "说明"}]
        }))
        .expect("slide");
        let mut page = page();
        page.table = None;
        ensure_table_from_page_plan(&mut slide, &page);
        assert_eq!(slide.kind, SlideKind::FeatureGrid);
        assert!(slide.table.is_none());
    }
}

#[cfg(test)]
mod quote_plan_tests {
    use super::*;
    use serde_json::json;

    fn page() -> PagePlan {
        serde_json::from_value(json!({
            "page_id": "4",
            "section_title": "观点",
            "page_title": "观点",
            "objective": "引用一段话",
            "key_points": [],
            "quote": {
                "text": "我们塑造工具，此后工具塑造我们。",
                "attribution": "马歇尔·麦克卢汉"
            }
        }))
        .expect("page plan")
    }

    #[test]
    fn the_documents_quote_overwrites_model_output_and_keeps_the_kind() {
        let mut slide: SlideBlueprint = serde_json::from_value(json!({
            "kind": "feature_grid",
            "title": "观点",
            "cards": [{"title": "卡片", "body": "说明"}],
            "quote": {"text": "模型编的引文", "attribution": "某人"}
        }))
        .expect("slide");
        ensure_quote_from_page_plan(&mut slide, &page());
        assert_eq!(slide.kind, SlideKind::QuoteFocus);
        let quote = slide.quote.expect("the document quote is attached");
        assert_eq!(quote.text, "我们塑造工具，此后工具塑造我们。");
        assert_eq!(quote.attribution.as_deref(), Some("马歇尔·麦克卢汉"));
    }

    #[test]
    fn pages_without_a_quote_are_untouched() {
        let mut slide: SlideBlueprint = serde_json::from_value(json!({
            "kind": "feature_grid",
            "title": "观点",
            "cards": [{"title": "卡片", "body": "说明"}]
        }))
        .expect("slide");
        let mut page = page();
        page.quote = None;
        ensure_quote_from_page_plan(&mut slide, &page);
        assert_eq!(slide.kind, SlideKind::FeatureGrid);
        assert!(slide.quote.is_none());
    }
}
