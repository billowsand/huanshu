use crate::assets::AssetCatalog;
use crate::config::GenerationConfig;
use crate::icon::IconIndex;
use crate::input::ParsedDocument;
use crate::lmstudio::LmStudioClient;
use crate::types::*;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::generator::icons::collect_icon_candidates;
use crate::generator::utils::{
    blueprint_schema_hint, parse_page_display_index, sanitize_filename, write_debug,
};

/// How much content a page of this canvas should carry.
///
/// A 32:9 page keeps the 16:9 height but doubles the width, so content sized
/// for 16:9 reads as an empty canvas (measured on a real 32:9 deck: three
/// cards of two lines each left more than half the page blank). These explicit
/// counts override the per-component ranges in the rules below; title/bodies
/// also get longer so the cards fill their columns.
fn canvas_rules(aspect: AspectRatio) -> String {
    match aspect {
        AspectRatio::Ratio16x9 => {
            "Canvas: standard 16:9 — use the per-component ranges above.".to_string()
        }
        AspectRatio::Ratio32x9 => [
            "Canvas: 32:9 ultra-wide, about twice the area of a 16:9 page. Fill it with substance — these counts override the ranges above: 4-6 cards for feature_grid / outcome_grid / issue_stack, 4-6 points for focus_example, 4-6 steps for step_flow, 3-5 phases with 3-5 steps each for process, 4-6 items for section_list, 4-6 timeline_events, 4-6 items per compare side, 4-6 items per SWOT quadrant, 4-6 preview cards for section_intro, 5-8 overview_items, 4-5 left_items and 4-6 layers for split_layers, 4-6 points for media, 4-6 stats for stat_board.",
            "Fill every structural field, not just prose: card layouts (feature_grid / outcome_grid / issue_stack) keep ody to one short sentence (50 characters at most) and add 3-4 items of 18 characters each plus a one-line conclusion wherever the schema has them — a paragraph-only card leaves half of a wide page empty. section_intro preview cards carry two sentences (50-80 characters); split_layers layers one full sentence each; media points one or two sentences.",
            "Quote concrete facts, figures, names or dates from the page's source material; never pad with generic filler, never end a field or an item with an ellipsis, and never cut a number short.",
        ]
        .join(" "),
        AspectRatio::Ratio48x9 => [
            "Canvas: 48:9 panoramic, about three times the area of a 16:9 page. Fill it with substance — these counts override the ranges above: 5-8 cards for feature_grid / outcome_grid / issue_stack, 5-8 points for focus_example, 5-8 steps for step_flow, 4-6 phases with 3-5 steps each for process, 5-8 items for section_list, 5-8 timeline_events, 5-8 items per compare side, 5-8 items per SWOT quadrant, 5-8 preview cards for section_intro, 6-10 overview_items, 5-6 left_items and 5-8 layers for split_layers, 5-7 points for media, 5-6 stats for stat_board.",
            "Fill every structural field, not just prose: card layouts (feature_grid / outcome_grid / issue_stack) keep ody to one short sentence (50 characters at most) and add 4-6 items of 20 characters each plus a one-line conclusion wherever the schema has them — a paragraph-only card leaves half of a wide page empty. section_intro preview cards carry two sentences (60-90 characters); split_layers layers one full sentence each; media points one or two sentences.",
            "Quote concrete facts, figures, names or dates from the page's source material; never pad with generic filler, never end a field or an item with an ellipsis, and never cut a number short.",
        ]
        .join(" "),
    }
}

pub async fn generate_one_slide(
    client: LmStudioClient,
    model: String,
    doc_title: String,
    page: PagePlan,
    layout: LayoutPlan,
    candidates: Vec<String>,
    schema_hint: &'static str,
    aspect: AspectRatio,
    debug_dir: PathBuf,
    prefix: String,
    slide_idx: usize,
) -> Result<SlideBlueprint> {
    generate_one_slide_inner(
        client,
        model,
        doc_title,
        page,
        layout,
        candidates,
        schema_hint,
        aspect,
        debug_dir,
        prefix,
        slide_idx,
        String::new(),
    )
    .await
}

async fn generate_one_slide_inner(
    client: LmStudioClient,
    model: String,
    doc_title: String,
    page: PagePlan,
    layout: LayoutPlan,
    candidates: Vec<String>,
    schema_hint: &'static str,
    aspect: AspectRatio,
    debug_dir: PathBuf,
    prefix: String,
    slide_idx: usize,
    extra_context: String,
) -> Result<SlideBlueprint> {
    let system = "You generate a single Huanshu slide blueprint as strict JSON. Return a content instance matching the supplied JSON Schema, never the schema itself. Follow the chosen component kind exactly. Keep text compact and presentation-ready. Faithfully express the content using the assigned component kind; do not substitute or simplify it into a different layout.";
    let user = format!(
        "Document title: {}\n\nPage plan:\n{}\n\nLayout plan:\n{}\n\nIcon candidates:\n{}\n\nSchema:\nReturn {{\"slide\": SlideBlueprint}}.\nComponent-specific schema:\n{}\nRules:\n- `slide.kind` must equal the chosen layout kind.\n- Follow the schema exactly; do not add extra top-level objects copied from page plan or layout plan.\n- Use only fields shown in the component-specific schema for this kind.\n- Never use unsupported fields such as `layout`, `content_shape`, `layout_intent`, `visual_need`, `object_count`, `argument_mode`, `density`, `section_label`, `description`, `content`, or `color`.\n- Use the same language as the source page. This document is Chinese, so all user-facing text must be Chinese.\n- Labels, panel titles, notes, and placeholders must also be Chinese when present.\n- All text fields are plain text rendered verbatim: never use Markdown or HTML syntax such as **bold**, *italic*, `code`, # headings, [links](url), leading list markers like '- ' / '* ' / '1. ', or line breaks inside a field. Put each list entry into its own array item instead. The only exception is LaTeX math: wrap inline formulas in $...$ and standalone formulas in $$...$$ when the source content contains formulas; apart from math, fields must stay free of Markdown and HTML.\n- Do not output `section`: the chapter number is filled in by the system from the document structure.\n- Use only tones amber, blue, green, red.\n- Use only icon names from the candidates list.\n- Never invent an image path or media id; images are attached by the user after generation.\n- Fill all required fields for the assigned component kind as shown in the schema.\n- `takeaway` is the page's bottom line, rendered as a band under the content: one sentence (30 characters at most), a claim rather than a topic label, never a duplicate of the page title.\n- {}\n- For section_intro: produce 2-6 preview cards for the upcoming sub-topics. On a wide canvas each card's `body` is two full sentences (50-80 characters) that name the sub-topic's concrete facts, not a one-line abstract — a one-line preview leaves its agenda row half empty. This is a chapter-opening overview, not a closing summary.\n- For feature_grid: produce 2-4 balanced cards, each with its own title and concise body/items.
- For stat_board: the page's substance is 3-6 figures. Emit `stats` only (no cards): each stat is {{value, unit, label, note, tone, icon}}. `value` is a figure and nothing else — a number, a share, an amount or a multiple, exactly as the source writes it (1783 / 6× / 64.4% / 3000 万); never round, never invent, and never use a name or code as the value; `unit` is the short unit (条评论 / 起事件 / 个 Δ); `label` is one line saying what the figure measures (20 characters at most); `note` is the context or source (25 characters at most). Use one tone per tile and keep the figures in the order the source argues them.\n- For section_list: produce 2-4 ordered list_items with step numbers.\n- For focus_example: produce 2-4 points plus a meaningful example_title and example_body.\n- For outcome_grid: produce 2-4 result cards with title, body, and an optional tag.\n- For split_layers: produce both left_items and layers.\n- For split_layers: left_items must explain responsibilities, value, constraints, interfaces, or operating principles. Do not make them mere repeats of the layer names.\n- For split_layers: layers must describe the actual architecture stack or module structure on the right side, using wording that complements rather than duplicates left_items.\n- For step_flow: produce 2-5 steps, each with title, body, icon, and tone. Steps should represent a clear linear process.\n- For process: produce 2-4 phases, each with phase label, title, icon, tone, and 2-4 steps. Include a highlight conclusion for each phase.\n- For compare: produce left and right panels, each with title, tone, icon, items, and conclusion. Items should have label, desc, and highlight flag. Set mode to 'side-by-side', 'pros-cons', or 'versus'.\n- For issue_stack: produce 2-4 stacked problem cards. Each card needs title, tone, icon, one concise body sentence, and 2-4 short items capturing pains, obstacles, or failure modes.\n- For swot: produce exactly 4 quadrants in this order: strengths, weaknesses, opportunities, threats.\n- For swot: quadrant titles must be short Chinese labels suitable for in-card flags, for example '优势', '劣势', '机会', '威胁'. Do not include English in quadrant titles.\n- For swot: each quadrant needs tone, icon, 2-4 short items, and a one-line summary. Also provide a short strategy sentence that synthesizes the matrix.\n- Do not collapse structured content into a plain list.\n- For chart_focus: the page plan carries a `chart` object from the document's ```chart block. Read it to write the interpretation, but do NOT output `chart`: the system attaches the document's chart data itself.\n- For chart_focus: produce 2-4 `points` that interpret the chart (key takeaways, trends, outliers), not a restatement of the data table. Only cite source values or clearly identified, correctly computed differences/percentages. Distinguish the largest value from the largest increase. Compare period-to-period differences before claiming acceleration or deceleration; equal absolute increments mean steady absolute growth. Every `points` entry is a complete object {{\"title\", \"body\"}}; never put a bare string such as \"02\" into the array.\n- For table_focus: the page plan carries a `table` object from the document's GFM pipe table. Read it to write the interpretation, but do NOT output `table`: the system attaches the document's table data itself.\n- For table_focus: produce 2-4 `points` that interpret the table (key comparisons, trends, outliers), not a restatement of the cells. Only cite values present in the table. Every `points` entry is a complete object {{\"title\", \"body\"}}; never put a bare string into the array.
- For quote_focus: the page plan carries a `quote` object from the document's Markdown blockquote. Read it to write the interpretation, but do NOT output `quote`: the system attaches the quotation itself.
- For quote_focus: produce 2-4 `points` that explain what the quotation claims and why it matters in this section, using only the quotation and the page's source excerpt. Do not paraphrase the quotation as if it were your own words or invent a different one. Every `points` entry is a complete object {{\"title\", \"body\"}}; never put a bare string into the array.\n- For media: this page carries author-supplied screenshots. Write 2-5 `points` that tell the reader what to look at in the images and what they prove; the captions in the page plan say what each image is. On a wide canvas each point runs two sentences (60-90 characters): what the image shows, then what it establishes. Do not output `media_items` or `media_layout`.\nReturn only JSON.",
        doc_title,
        serde_json::to_string_pretty(&page).unwrap_or_default(),
        serde_json::to_string_pretty(&layout).unwrap_or_default(),
        serde_json::to_string_pretty(&candidates).unwrap_or_default(),
        schema_hint,
        canvas_rules(aspect),
    );
    let user = if extra_context.is_empty() {
        user
    } else {
        format!("{user}\n\nIMPORTANT CONTEXT FOR THIS REGENERATION:\n{extra_context}")
    };
    let user = match &page.chart {
        Some(chart) => user + &crate::generator::chart_facts::prompt(chart),
        None => user,
    };
    let resp = request_blueprint(
        &client,
        &model,
        system,
        &user,
        &layout.kind,
        Some((&debug_dir, &prefix)),
    )
    .await
    .with_context(|| {
        format!(
            "failed generating slide {} (page {}, kind={:?})",
            slide_idx + 1,
            page.page_id,
            layout.kind
        )
    })?;
    Ok(resp.slide)
}

/// Invalid JSON/structure cannot enter the later typed repair loop. Ask the model to
/// correct its full response while preserving the assigned kind. Never discard invalid
/// content or pretend a fallback page was a successful generation. Keep every attempt.
async fn request_blueprint(
    client: &LmStudioClient,
    model: &str,
    system: &str,
    user: &str,
    kind: &SlideKind,
    debug: Option<(&Path, &str)>,
) -> Result<BlueprintWrapper> {
    let mut correction = String::new();
    for attempt in 0..3 {
        let request = if correction.is_empty() {
            user.to_string()
        } else {
            format!("{user}\n\nCORRECT THE PREVIOUS RESPONSE:\n{correction}")
        };
        let prefix = debug.map(|(_, prefix)| {
            if attempt == 0 {
                prefix.to_string()
            } else {
                format!("{prefix}-contract-retry-{attempt}")
            }
        });
        if let (Some((dir, _)), Some(prefix)) = (debug, &prefix) {
            write_debug(dir, &format!("{prefix}.system.txt"), system)?;
            write_debug(dir, &format!("{prefix}.user.txt"), &request)?;
        }
        // Transport/authentication failures are not malformed model output: propagate them.
        let raw = client.generate_text(model, system, &request).await?;
        if let (Some((dir, _)), Some(prefix)) = (debug, &prefix) {
            write_debug(dir, &format!("{prefix}.raw.txt"), &raw)?;
        }
        match crate::generator::utils::parse_blueprint_with_repair(&raw, kind) {
            Ok(response) => {
                if let (Some((dir, _)), Some(prefix)) = (debug, &prefix) {
                    write_debug(
                        dir,
                        &format!("{prefix}.parsed.json"),
                        &serde_json::to_string_pretty(&response)?,
                    )?;
                }
                return Ok(response);
            }
            Err(error) => {
                if let (Some((dir, _)), Some(prefix)) = (debug, &prefix) {
                    write_debug(dir, &format!("{prefix}.error.txt"), &format!("{error:#}"))?;
                }
                if attempt == 2 {
                    return Err(error.context("blueprint contract still invalid after 3 attempts"));
                }
                eprintln!(
                    "blueprint contract retry {} for {}: {error:#}",
                    attempt + 1,
                    kind.as_str()
                );
                correction = format!(
                    "Validation failed: {error:#}\nReturn a complete corrected JSON instance, not a JSON Schema. \
                    Keep slide.kind='{}'. Do not change the layout, drop source content, or insert strings \
                    into arrays whose items must be objects. Follow the supplied schema's field names, types and enums. \
                    Optional fields may be omitted.\nPrevious response:\n{}",
                    kind.as_str(), raw.chars().take(12_000).collect::<String>()
                );
            }
        }
    }
    unreachable!("bounded attempts return on success or final error")
}

/// Repair a single slide given free-form user feedback.
///
/// `icon_index` and `assets` are optional — pass `None` when not available
/// `icon_index` is optional — pass `None` when not available (e.g. in tests) and the
/// prompt will simply omit the candidates.
pub async fn repair_single_slide(
    config: &GenerationConfig,
    blueprint: &SlideBlueprint,
    feedback: &str,
    icon_index: Option<&IconIndex>,
) -> Result<SlideBlueprint> {
    use crate::generator::icons::collect_icon_candidates_from_slide;
    use crate::generator::utils::blueprint_schema_hint;

    let client = config.llm_client()?;
    let schema_hint = blueprint_schema_hint(&blueprint.kind);

    let icon_section = icon_index
        .map(|idx| {
            let candidates = collect_icon_candidates_from_slide(idx, blueprint);
            format!(
                "\n\nAvailable icon candidates (use ONLY these, prefix i-carbon:):\n{}",
                serde_json::to_string_pretty(&candidates).unwrap_or_default()
            )
        })
        .unwrap_or_default();

    let system = "You repair a single Slidev slide blueprint based on user feedback. Return strictly the corrected JSON object with a 'slide' wrapper. Preserve the slide kind and all valid content. Use only icon names from the provided candidates list (i-carbon: prefix only). All text fields are plain text: never use Markdown or HTML syntax (**bold**, list markers, # headings, `code`, links) or line breaks inside a field. The only exception is LaTeX math: keep any $...$ inline formulas and $$...$$ display formulas intact; apart from math, fields must stay free of Markdown and HTML.";
    let user = format!(
        "Current slide blueprint:\n{}\n\nUser feedback:\n{}\n\nComponent schema:\n{}{}\n\nReturn {{\"slide\": <corrected blueprint>}}. Keep the same kind. Apply the feedback while preserving valid content. Return only JSON.",
        serde_json::to_string_pretty(blueprint).unwrap_or_default(),
        feedback,
        schema_hint,
        icon_section,
    );

    let prefix = format!("repair-{}", uuid::Uuid::new_v4());
    let user = match &blueprint.chart {
        Some(chart) => user + &crate::generator::chart_facts::prompt(chart),
        None => user,
    };
    let resp = request_blueprint(
        &client,
        &config.llm.model,
        system,
        &user,
        &blueprint.kind,
        Some((&config.debug_dir, &prefix)),
    )
    .await
    .context("failed to repair slide")?;

    let mut repaired = resp.slide;
    // Chapter/aspect are application state; source chart data and author-supplied images are
    // never model-authored.
    repaired.aspect_ratio = blueprint.aspect_ratio;
    repaired.section = blueprint.section.clone();
    if blueprint.kind == SlideKind::ChartFocus {
        repaired.chart = blueprint.chart.clone();
    }
    if blueprint.kind == SlideKind::TableFocus {
        repaired.table = blueprint.table.clone();
    }
    if blueprint.kind == SlideKind::QuoteFocus {
        repaired.quote = blueprint.quote.clone();
    }
    repaired.media_items = blueprint.media_items.clone();
    repaired.media_layout = blueprint.media_layout.clone();
    Ok(repaired)
}

/// Re-generate specific slides from scratch using the full content-generation prompt.
/// `failing` is a list of `(slide_idx_0based, previous_kind_label, validation_errors)`.
/// The previous kind and errors are injected into the prompt so the LLM knows what to avoid.
pub async fn regenerate_slides_at(
    client: &LmStudioClient,
    config: &GenerationConfig,
    doc: &ParsedDocument,
    page_plans: &[PagePlan],
    layout_plans: &[LayoutPlan],
    slides: &mut Vec<SlideBlueprint>,
    failing: &[(usize, String, Vec<String>)],
    icon_index: &IconIndex,
    debug_dir: &Path,
    round: usize,
) -> Result<()> {
    let layout_by_id: BTreeMap<&str, &LayoutPlan> = layout_plans
        .iter()
        .map(|l| (l.page_id.as_str(), l))
        .collect();

    for (idx, prev_kind, errors) in failing {
        let Some(page) = page_plans.get(*idx) else {
            continue;
        };
        let Some(layout) = layout_by_id.get(page.page_id.as_str()) else {
            continue;
        };
        let candidates = collect_icon_candidates(icon_index, page, layout);
        let schema_hint = blueprint_schema_hint(&layout.kind);
        let prefix = format!(
            "03-slide-{:02}-{}-regen-r{}",
            parse_page_display_index(&page.page_id).unwrap_or(*idx + 1),
            sanitize_filename(&page.page_id),
            round + 1,
        );
        let extra_context = if prev_kind.is_empty() && errors.is_empty() {
            String::new()
        } else {
            format!(
                "Previous attempt used component kind '{}' and failed validation:\n{}\nDo NOT use '{}' again. Choose a different component kind that better fits the content.",
                prev_kind,
                errors.join("\n"),
                prev_kind,
            )
        };
        match generate_one_slide_inner(
            client.clone(),
            config.llm.model.clone(),
            doc.title.clone(),
            page.clone(),
            (*layout).clone(),
            candidates,
            schema_hint,
            config.aspect_ratio,
            debug_dir.to_path_buf(),
            prefix,
            *idx,
            extra_context,
        )
        .await
        {
            Ok(new_slide) => {
                if let Some(slot) = slides.get_mut(*idx) {
                    *slot = new_slide;
                }
            }
            Err(e) => {
                eprintln!("regenerate_slides_at: slide {} failed: {e}", idx + 1);
                // Leave the current (broken) slide in place; it will be caught
                // by the next validation round or replaced by the fallback.
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Single-page pipeline (for the concurrent per-page architecture)
// ---------------------------------------------------------------------------

/// Per-page pipeline stage labels, emitted as events to the frontend.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageStage {
    Planning,
    Layout,
    Content,
    Normalizing,
    Validating,
    Done,
}

/// Phase A of the per-page pipeline: enrich the page plan and collect ranked
/// layout candidates. Runs concurrently across pages and never fails (each step
/// has a deterministic fallback). The final kind is chosen deck-wide by
/// `planning::assign_layouts` once every page has been planned.
pub async fn plan_single_page(
    llm_client: &LmStudioClient,
    config: &GenerationConfig,
    doc: &ParsedDocument,
    base_page_plan: PagePlan,
    slide_index: usize,
    debug_dir: &Path,
    on_stage: std::sync::Arc<dyn Fn(usize, PageStage, Option<&str>) + Send + Sync>,
) -> (PagePlan, Vec<LayoutCandidate>) {
    // Stage 1: Enrich page plan
    on_stage(slide_index, PageStage::Planning, Some("丰富页面规划"));
    let page_plan = crate::generator::planning::enrich_one_page_plan(
        llm_client,
        config,
        doc,
        &base_page_plan,
        debug_dir,
    )
    .await;

    // Stage 2: Layout candidates (assignment happens deck-wide afterwards)
    on_stage(slide_index, PageStage::Layout, Some("评估候选布局"));
    let candidates = crate::generator::planning::layout_candidates_for_page(
        llm_client, config, &page_plan, debug_dir,
    )
    .await;

    (page_plan, candidates)
}

/// Phase B of the per-page pipeline, run after deck-level layout assignment:
/// content → normalize → validate + repair.
pub async fn generate_single_page_pipeline(
    llm_client: &LmStudioClient,
    embedding_client: &LmStudioClient,
    config: &GenerationConfig,
    doc: &ParsedDocument,
    page_plan: PagePlan,
    layout_plan: LayoutPlan,
    slide_index: usize,
    icon_index: &IconIndex,
    assets: &AssetCatalog,
    debug_dir: &Path,
    on_stage: std::sync::Arc<dyn Fn(usize, PageStage, Option<&str>) + Send + Sync>,
) -> Result<SlideBlueprint> {
    let page_id = page_plan.page_id.clone();

    // Stage 3: Content generation
    on_stage(slide_index, PageStage::Content, Some("生成页面内容"));

    let display_index =
        crate::generator::utils::parse_page_display_index(&page_id).unwrap_or(slide_index + 1);
    let prefix = format!(
        "03-slide-{:02}-{}",
        display_index,
        crate::generator::utils::sanitize_filename(&page_id)
    );

    let candidates = {
        let sem_cands = crate::generator::icons::precompute_semantic_candidates(
            embedding_client,
            &config.embedding.model,
            icon_index,
            std::slice::from_ref(&page_plan),
            std::slice::from_ref(&layout_plan),
        )
        .await
        .unwrap_or_else(|_| vec![Vec::new()]);
        let sem = sem_cands.into_iter().next().unwrap_or_default();
        if sem.is_empty() {
            crate::generator::icons::collect_icon_candidates(icon_index, &page_plan, &layout_plan)
        } else {
            sem
        }
    };

    let schema_hint = crate::generator::utils::blueprint_schema_hint(&layout_plan.kind);

    let mut slide = generate_one_slide(
        llm_client.clone(),
        config.llm.model.clone(),
        doc.title.clone(),
        page_plan.clone(),
        layout_plan.clone(),
        candidates,
        schema_hint,
        config.aspect_ratio,
        debug_dir.to_path_buf(),
        prefix,
        slide_index,
    )
    .await?;

    // Stage 4: Normalize
    on_stage(slide_index, PageStage::Normalizing, Some("规范化修复"));
    crate::generator::normalize::normalize_one_blueprint(
        &mut slide,
        embedding_client,
        &config.embedding.model,
        icon_index,
        assets,
        config.aspect_ratio,
    )
    .await?;

    // The chart/table are document data, attached by code before validation (the model only
    // writes the interpretation); a missing one must not send the page into repair.
    crate::generator::normalize::ensure_chart_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_table_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_quote_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_takeaway_from_page_plan(&mut slide, &page_plan);
    // Same for the page's screenshots: the model writes the interpretation, the images and
    // their composition are attached here so repair can never swap them away.
    crate::generator::normalize::ensure_media_from_page_plan(&mut slide, &page_plan);

    // Stage 5: Validate + repair
    on_stage(slide_index, PageStage::Validating, Some("校验与修复"));
    let mut slide = crate::generator::normalize::repair_one_slide(
        llm_client,
        embedding_client,
        config,
        doc,
        &page_plan,
        &layout_plan,
        slide,
        icon_index,
        assets,
        debug_dir,
        slide_index,
    )
    .await?;
    // The chapter number comes from the document structure, never from the LLM.
    crate::generator::normalize::stamp_section_number(&mut slide, &page_plan);
    // Repair may have dropped an invented reference, and the model may simply have left the
    // image empty: fall back to the asset the page plan picked so the page still shows one.
    crate::generator::normalize::ensure_image_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_chart_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_table_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_quote_from_page_plan(&mut slide, &page_plan);
    crate::generator::normalize::ensure_media_from_page_plan(&mut slide, &page_plan);

    on_stage(slide_index, PageStage::Done, None);
    Ok(slide)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 32:9 / 48:9 pages need to ask for more content, and the per-component
    /// counts in that guidance must stay above the caps normalize/validate
    /// enforce — otherwise the model is told to produce cards that are then
    /// silently truncated.
    #[test]
    fn wide_canvases_ask_for_more_content_than_they_allow() {
        let standard = canvas_rules(AspectRatio::Ratio16x9);
        assert!(
            standard.contains("use the per-component ranges"),
            "{standard}"
        );
        assert!(!standard.contains("4-6 cards"), "{standard}");

        for (aspect, cards, points, section_chars) in [
            (
                AspectRatio::Ratio32x9,
                "4-6 cards",
                "4-6 points",
                "50-80 characters",
            ),
            (
                AspectRatio::Ratio48x9,
                "5-8 cards",
                "5-8 points",
                "60-90 characters",
            ),
        ] {
            let rules = canvas_rules(aspect);
            assert!(rules.contains(cards), "{aspect:?}: {rules}");
            assert!(rules.contains(points), "{aspect:?}: {rules}");
            // Cards stay short and carry their structural fields, so a wide page
            // is not a column of paragraphs with an empty lower half.
            assert!(
                rules.contains("50 characters at most"),
                "{aspect:?}: {rules}"
            );
            assert!(
                rules.contains("section_intro preview cards carry two sentences"),
                "{aspect:?}: {rules}"
            );
            assert!(rules.contains(section_chars), "{aspect:?}: {rules}");
            assert!(
                rules.contains("never end a field or an item with an ellipsis"),
                "{rules}"
            );
        }

        // The upper bounds stay within the caps the pipeline enforces.
        let wide = AspectRatio::Ratio32x9;
        assert!(6 <= wide.card_limit(4));
        assert!(5 <= wide.sequence_limit(5));
        let panoramic = AspectRatio::Ratio48x9;
        assert!(8 <= panoramic.card_limit(4));
        assert!(8 <= panoramic.sequence_limit(5));
    }
}
