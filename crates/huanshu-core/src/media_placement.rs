//! Page-scoped media placement for the editor.
//!
//! Media used to be matched to pages by a vision model during generation. That was
//! probabilistic and silently dropped images when the chosen layout had no image area.
//! This module makes placement explicit: the user picks a page, and the image references
//! live on that slide as `media_items`. The functions are pure over the deck JSON so the
//! interface never re-implements the rules.

use serde_json::{json, Value};

use crate::editor_schema::EditorSchema;
use crate::slide_edit::{self, DeckEdit};
use crate::types::AspectRatio;

/// Per-page image cap; more than this should be split into pages or use `feature`.
pub const MAX_MEDIA_PER_PAGE: usize = 6;
/// Points copied into a converted media page.
const MAX_CONVERTED_POINTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaInsertMode {
    /// Append to an existing media page (or to a spotlight page's gallery).
    Append,
    /// Convert the target page into a media page, harvesting what text it can.
    Convert,
    /// Insert a new media page after the target page.
    NewPageAfter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItemInput {
    pub reference: String,
    pub caption: Option<String>,
}

impl MediaItemInput {
    pub fn new(reference: impl Into<String>, caption: Option<String>) -> Self {
        Self {
            reference: reference.into(),
            caption,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAttachReport {
    pub mode: MediaInsertMode,
    /// Page the editor should switch to after the operation.
    pub page: usize,
    pub converted: bool,
    /// Structural sections that could not survive a conversion (for the dialog copy).
    pub dropped: Vec<String>,
    /// References that were duplicated or dropped by the per-page cap.
    pub skipped: Vec<String>,
}

/// Attach images to a page.
pub fn attach_media(
    schema: &EditorSchema,
    deck: &[Value],
    page: usize,
    items: &[MediaItemInput],
    mode: MediaInsertMode,
) -> Result<(DeckEdit, MediaAttachReport), String> {
    if page >= deck.len() {
        return Err("页面索引无效".to_string());
    }
    let target = &deck[page];
    let kind = kind_of(target);
    let normalized = normalize_items(items);
    if normalized.is_empty() {
        return Err("没有可插入的图片".to_string());
    }

    match mode {
        MediaInsertMode::Append => {
            if kind == "media" {
                let mut slide = target.clone();
                let skipped = append_to_media_items(&mut slide, &normalized);
                let mut deck = deck.to_vec();
                deck[page] = slide;
                Ok((
                    DeckEdit { deck, active: page },
                    report(mode, page, false, &[], &skipped),
                ))
            } else if kind == "spotlight" {
                let mut slide = target.clone();
                let skipped = append_to_spotlight_images(&mut slide, &normalized);
                let mut deck = deck.to_vec();
                deck[page] = slide;
                Ok((
                    DeckEdit { deck, active: page },
                    report(mode, page, false, &[], &skipped),
                ))
            } else {
                Err("目标页不是图文页，请选择「转换本页」或「在下一页新建图文页」".to_string())
            }
        }
        MediaInsertMode::Convert => {
            if kind == "media" {
                let mut slide = target.clone();
                let skipped = append_to_media_items(&mut slide, &normalized);
                let mut deck = deck.to_vec();
                deck[page] = slide;
                return Ok((
                    DeckEdit { deck, active: page },
                    report(mode, page, false, &[], &skipped),
                ));
            }
            if matches!(
                kind.as_str(),
                "cover" | "overview" | "closing" | "chart_focus" | "table_focus" | "quote_focus"
            ) {
                return Err(
                    "封面、目录、结尾、图表页、表格页与引文页不能转换为图文页，请选择「在下一页新建」"
                        .to_string(),
                );
            }
            let (mut slide, dropped) = convert_to_media(schema, target);
            let skipped = append_to_media_items(&mut slide, &normalized);
            let mut deck = deck.to_vec();
            deck[page] = slide;
            Ok((
                DeckEdit { deck, active: page },
                report(mode, page, kind != "media", &dropped, &skipped),
            ))
        }
        MediaInsertMode::NewPageAfter => {
            let source = if kind == "media" {
                // A new page should not inherit the previous page's images; only its
                // common layout fields are useful.
                let mut source = target.clone();
                if let Some(object) = source.as_object_mut() {
                    object.remove("media_items");
                    object.remove("media_layout");
                }
                source
            } else {
                target.clone()
            };
            let mut slide = slide_edit::create_kind_blueprint(schema, "media", Some(&source));
            slide["media_items"] = Value::Array(Vec::new());
            slide["media_layout"] = json!("auto");
            let skipped = append_to_media_items(&mut slide, &normalized);
            let at = page + 1;
            let mut deck = deck.to_vec();
            deck.insert(at.min(deck.len()), slide);
            Ok((
                DeckEdit { deck, active: at },
                report(mode, at, false, &[], &skipped),
            ))
        }
    }
}

/// Remove one image from a media page.
pub fn remove_media(deck: &[Value], page: usize, index: usize) -> Option<DeckEdit> {
    let slide = deck.get(page)?;
    if kind_of(slide) != "media" {
        return None;
    }
    let mut items = media_items_of(slide);
    if index >= items.len() {
        return None;
    }
    items.remove(index);
    let mut slide = slide.clone();
    slide["media_items"] = Value::Array(items);
    let mut deck = deck.to_vec();
    deck[page] = slide;
    Some(DeckEdit { deck, active: page })
}

/// Swap one image with its neighbour.
pub fn move_media(deck: &[Value], page: usize, index: usize, dir: i64) -> Option<DeckEdit> {
    let slide = deck.get(page)?;
    if kind_of(slide) != "media" {
        return None;
    }
    let mut items = media_items_of(slide);
    let target = index as i64 + dir;
    if target < 0 || target as usize >= items.len() {
        return None;
    }
    items.swap(index, target as usize);
    let mut slide = slide.clone();
    slide["media_items"] = Value::Array(items);
    let mut deck = deck.to_vec();
    deck[page] = slide;
    Some(DeckEdit { deck, active: page })
}

/// Split a media page into one page per image: the first page keeps the text, later pages
/// are image-only. Returns `None` when there is nothing to split.
pub fn split_media_pages(deck: &[Value], page: usize) -> Option<DeckEdit> {
    let slide = deck.get(page)?;
    if kind_of(slide) != "media" {
        return None;
    }
    let items = media_items_of(slide);
    if items.len() < 2 {
        return None;
    }
    let mut deck = deck.to_vec();
    let first = items[0].clone();
    let mut head = slide.clone();
    head["media_items"] = Value::Array(vec![first]);
    deck[page] = head;

    for (offset, item) in items.into_iter().enumerate().skip(1) {
        let mut next = slide.clone();
        next["media_items"] = Value::Array(vec![item]);
        next["points"] = Value::Array(Vec::new());
        next["note"] = Value::Null;
        next["footer"] = Value::Null;
        deck.insert(page + offset, next);
    }
    Some(DeckEdit { deck, active: page })
}

/// How many manually inserted images the deck carries, for the "regenerating replaces
/// the deck" warning. Only `media_items` count: they are the images the user placed
/// themselves, and regenerating the deck throws them away.
pub fn media_count(deck: &[Value]) -> usize {
    deck.iter()
        .map(|slide| {
            media_items_of(slide)
                .iter()
                .filter(|item| {
                    item["reference"]
                        .as_str()
                        .is_some_and(|reference| !reference.trim().is_empty())
                })
                .count()
        })
        .sum()
}

/// Pages (0-based) that already use a reference, for the picker's "已用于 P…" label.
pub fn media_usage(deck: &[Value], reference: &str) -> Vec<usize> {
    deck.iter()
        .enumerate()
        .filter(|(_, slide)| match kind_of(slide).as_str() {
            "media" => media_items_of(slide)
                .iter()
                .any(|item| item["reference"].as_str() == Some(reference)),
            "spotlight" => {
                slide
                    .get("image")
                    .and_then(Value::as_str)
                    .is_some_and(|image| image == reference)
                    || slide
                        .get("images")
                        .and_then(Value::as_array)
                        .is_some_and(|images| {
                            images.iter().any(|image| image.as_str() == Some(reference))
                        })
            }
            _ => false,
        })
        .map(|(index, _)| index)
        .collect()
}

/// Convert a non-media slide into a media slide, keeping title-ish fields and up to four
/// points. The returned list names structural sections that were dropped.
///
/// Refuses `cover` / `overview` / `closing` / `chart_focus` / `table_focus` / `quote_focus`:
/// those either have no body or own their single visual element (the chart, the table or
/// the quotation), so a new media page is the honest option.
pub fn convert_to_media(schema: &EditorSchema, slide: &Value) -> (Value, Vec<String>) {
    let kind = kind_of(slide);
    let mut media = slide_edit::create_kind_blueprint(schema, "media", Some(slide));
    let (points, dropped) = harvest_points(slide, &kind);
    media["points"] = Value::Array(points);
    // A spotlight page's single image / gallery becomes the media page's first images.
    let mut migrated = Vec::new();
    if kind == "spotlight" {
        if let Some(image) = slide.get("image").and_then(Value::as_str) {
            if !image.trim().is_empty() {
                migrated.push(json!({ "reference": image, "caption": "" }));
            }
        }
        for image in slide
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !image.trim().is_empty()
                && !migrated
                    .iter()
                    .any(|item| item["reference"].as_str() == Some(image))
            {
                migrated.push(json!({ "reference": image, "caption": "" }));
            }
        }
    }
    media["media_items"] = Value::Array(migrated);
    media["media_layout"] = json!("auto");
    (media, dropped)
}

fn normalize_items(items: &[MediaItemInput]) -> Vec<MediaItemInput> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let reference = item.reference.trim();
        if reference.is_empty() || !seen.insert(reference.to_string()) {
            continue;
        }
        let caption = item
            .caption
            .as_deref()
            .map(str::trim)
            .filter(|caption| !caption.is_empty())
            .map(str::to_string);
        out.push(MediaItemInput {
            reference: reference.to_string(),
            caption,
        });
    }
    out
}

fn append_to_media_items(slide: &mut Value, items: &[MediaItemInput]) -> Vec<String> {
    let mut existing = media_items_of(slide);
    let mut skipped = Vec::new();
    let mut seen: std::collections::HashSet<String> = existing
        .iter()
        .filter_map(|item| item["reference"].as_str().map(str::to_string))
        .collect();
    for item in items {
        if seen.len() >= MAX_MEDIA_PER_PAGE {
            skipped.push(item.reference.clone());
            continue;
        }
        if !seen.insert(item.reference.clone()) {
            skipped.push(item.reference.clone());
            continue;
        }
        existing.push(json!({
            "reference": item.reference,
            "caption": item.caption.clone().unwrap_or_default(),
        }));
    }
    slide["media_items"] = Value::Array(existing);
    if slide
        .get("media_layout")
        .and_then(Value::as_str)
        .is_none_or(|layout| !crate::editor_schema::MEDIA_LAYOUTS.contains(&layout))
    {
        slide["media_layout"] = json!("auto");
    }
    skipped
}

fn append_to_spotlight_images(slide: &mut Value, items: &[MediaItemInput]) -> Vec<String> {
    let mut images: Vec<String> = slide
        .get("images")
        .and_then(Value::as_array)
        .map(|images| {
            images
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut skipped = Vec::new();
    let mut seen: std::collections::HashSet<String> = images.iter().cloned().collect();
    if let Some(image) = slide.get("image").and_then(Value::as_str) {
        seen.insert(image.to_string());
    }
    for item in items {
        if images.len() >= MAX_MEDIA_PER_PAGE {
            skipped.push(item.reference.clone());
            continue;
        }
        if !seen.insert(item.reference.clone()) {
            skipped.push(item.reference.clone());
            continue;
        }
        images.push(item.reference.clone());
    }
    slide["images"] = Value::Array(images.into_iter().map(Value::String).collect());
    skipped
}

fn report(
    mode: MediaInsertMode,
    page: usize,
    converted: bool,
    dropped: &[String],
    skipped: &[String],
) -> MediaAttachReport {
    MediaAttachReport {
        mode,
        page,
        converted,
        dropped: dropped.to_vec(),
        skipped: skipped.to_vec(),
    }
}

fn kind_of(slide: &Value) -> String {
    slide
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn media_items_of(slide: &Value) -> Vec<Value> {
    slide
        .get("media_items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Harvest 2-4 text points from any layout that can be reduced to title/body pairs.
fn harvest_points(slide: &Value, kind: &str) -> (Vec<Value>, Vec<String>) {
    let mut points = Vec::new();
    let mut dropped = Vec::new();

    let existing = slide.get("points").and_then(Value::as_array);
    if let Some(existing) = existing.filter(|points| !points.is_empty()) {
        points.extend(existing.iter().take(MAX_CONVERTED_POINTS).cloned());
    } else {
        match kind {
            "feature_grid" | "section_intro" | "issue_stack" | "outcome_grid" => {
                points.extend(array_points(slide, "cards", "title", "body", "items"));
            }
            "spotlight" => {
                points.extend(array_points(slide, "panels", "title", "body", "items"));
            }
            "section_list" => {
                points.extend(array_points(slide, "list_items", "title", "body", ""));
            }
            "split_layers" => {
                points.extend(array_points(slide, "left_items", "title", "body", ""));
            }
            "center_grid" => {
                points.extend(array_points(slide, "center_items", "title", "desc", ""));
            }
            "timeline" => {
                points.extend(array_points(slide, "timeline_events", "title", "body", ""));
            }
            "step_flow" => {
                points.extend(array_points(slide, "steps", "title", "body", ""));
            }
            "process" => {
                points.extend(array_points(slide, "phases", "title", "subtitle", "steps"));
            }
            "compare" => {
                if let Some(compare) = slide.get("compare_data") {
                    for side in ["left", "right"] {
                        if let Some(side) = compare.get(side) {
                            let title = side
                                .get("title")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            let body = side
                                .get("items")
                                .and_then(Value::as_array)
                                .map(|items| {
                                    items
                                        .iter()
                                        .filter_map(|item| {
                                            item.get("label").and_then(Value::as_str)
                                        })
                                        .collect::<Vec<_>>()
                                        .join("；")
                                })
                                .unwrap_or_default();
                            points.push(json!({ "title": title, "body": body }));
                        }
                    }
                }
            }
            "swot" => {
                if let Some(swot) = slide.get("swot_data") {
                    for quadrant in swot
                        .get("quadrants")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        let title = quadrant
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let body = quadrant
                            .get("items")
                            .and_then(Value::as_array)
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join("；")
                            })
                            .unwrap_or_default();
                        points.push(json!({ "title": title, "body": body }));
                    }
                }
            }
            "focus_example" => {
                let title = slide
                    .get("example_title")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let body = slide
                    .get("example_body")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if !title.is_empty() || !body.is_empty() {
                    points.push(json!({ "title": title, "body": body }));
                }
            }
            _ => {}
        }
    }

    points.retain(|point| {
        point
            .get("title")
            .and_then(Value::as_str)
            .is_some_and(|title| !title.trim().is_empty())
            || point
                .get("body")
                .and_then(Value::as_str)
                .is_some_and(|body| !body.trim().is_empty())
    });
    if points.len() > MAX_CONVERTED_POINTS {
        points.truncate(MAX_CONVERTED_POINTS);
    }
    points = points
        .into_iter()
        .map(|point| {
            json!({
                "title": point.get("title").and_then(Value::as_str).unwrap_or(""),
                "body": point.get("body").and_then(Value::as_str).unwrap_or(""),
            })
        })
        .collect();

    for key in [
        "cards",
        "panels",
        "left_items",
        "layers",
        "list_items",
        "ranking",
        "center_items",
        "timeline_events",
        "steps",
        "phases",
        "compare_data",
        "swot_data",
        "overview_items",
    ] {
        if slide
            .get(key)
            .is_some_and(|value| value.as_array().is_some_and(|items| !items.is_empty()))
        {
            dropped.push(key.to_string());
        }
    }
    (points, dropped)
}

fn array_points(
    slide: &Value,
    key: &str,
    title_key: &str,
    body_key: &str,
    items_key: &str,
) -> Vec<Value> {
    slide
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| {
            let title = item
                .get(title_key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let body = item
                .get(body_key)
                .and_then(Value::as_str)
                .filter(|body| !body.trim().is_empty())
                .map(str::to_string)
                .or_else(|| {
                    if items_key.is_empty() {
                        return None;
                    }
                    item.get(items_key)
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(|value| {
                                    value
                                        .as_str()
                                        .or_else(|| value.get("label").and_then(Value::as_str))
                                        .or_else(|| value.get("desc").and_then(Value::as_str))
                                })
                                .collect::<Vec<_>>()
                                .join("；")
                        })
                        .filter(|body| !body.is_empty())
                })
                .unwrap_or_default();
            json!({ "title": title, "body": body })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> EditorSchema {
        crate::editor_schema::editor_schema()
    }

    fn deck() -> Vec<Value> {
        vec![
            json!({"kind":"cover","title":"封面"}),
            json!({
                "kind":"feature_grid",
                "section":"02",
                "title":"总体架构",
                "cards":[
                    {"title":"感知层","body":"采集数据"},
                    {"title":"平台层","body":"统一治理"},
                    {"title":"应用层","body":"业务交付"},
                ],
            }),
            json!({
                "kind":"media",
                "title":"现状图",
                "media_layout":"auto",
                "media_items":[{"reference":"media:1","caption":"现状"}],
                "points":[{"title":"保留","body":"这段文字不动"}],
            }),
            json!({"kind":"closing","title":"结束"}),
        ]
    }

    fn item(reference: &str) -> MediaItemInput {
        MediaItemInput::new(reference, Some(format!("{reference} 的图注")))
    }

    #[test]
    fn new_page_after_copies_the_title_and_lands_on_the_new_page() {
        let schema = schema();
        let deck = deck();
        let (edit, report) = attach_media(
            &schema,
            &deck,
            1,
            &[item("media:7")],
            MediaInsertMode::NewPageAfter,
        )
        .expect("attach");
        assert_eq!(edit.active, 2);
        assert_eq!(edit.deck.len(), deck.len() + 1);
        assert_eq!(edit.deck[2]["kind"], "media");
        assert_eq!(edit.deck[2]["title"], "总体架构");
        assert_eq!(edit.deck[2]["media_items"][0]["reference"], "media:7");
        assert!(report.skipped.is_empty());
        // The source page is untouched.
        assert_eq!(edit.deck[1]["kind"], "feature_grid");
        assert_eq!(edit.deck[1]["cards"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn conversion_keeps_the_title_and_turns_cards_into_points() {
        let schema = schema();
        let deck = deck();
        let (edit, report) = attach_media(
            &schema,
            &deck,
            1,
            &[item("media:7")],
            MediaInsertMode::Convert,
        )
        .expect("convert");
        assert!(report.converted);
        assert!(report.dropped.contains(&"cards".to_string()));
        let slide = &edit.deck[1];
        assert_eq!(slide["kind"], "media");
        assert_eq!(slide["title"], "总体架构");
        assert_eq!(slide["section"], "02");
        assert_eq!(slide["points"].as_array().unwrap().len(), 3);
        assert_eq!(slide["points"][0]["title"], "感知层");
        assert_eq!(slide["media_items"][0]["reference"], "media:7");
    }

    #[test]
    fn append_dedupes_and_caps_at_six_per_page() {
        let schema = schema();
        let deck = deck();
        let (edit, report) = attach_media(
            &schema,
            &deck,
            2,
            &[item("media:1"), item("media:2")],
            MediaInsertMode::Append,
        )
        .expect("append");
        assert_eq!(edit.deck[2]["media_items"].as_array().unwrap().len(), 2);
        assert_eq!(report.skipped, vec!["media:1".to_string()]);

        let mut full = deck;
        full[2]["media_items"] = Value::Array(
            (1..=6)
                .map(|id| json!({"reference": format!("media:{id}"), "caption": ""}))
                .collect(),
        );
        let (edit, report) = attach_media(
            &schema,
            &full,
            2,
            &[item("media:9")],
            MediaInsertMode::Append,
        )
        .expect("append full");
        assert_eq!(edit.deck[2]["media_items"].as_array().unwrap().len(), 6);
        assert_eq!(report.skipped, vec!["media:9".to_string()]);
    }

    #[test]
    fn convert_refuses_cover_chart_table_and_quote_pages() {
        let schema = schema();
        let deck = deck();
        assert!(attach_media(
            &schema,
            &deck,
            0,
            &[item("media:7")],
            MediaInsertMode::Convert
        )
        .is_err());
        let chart = vec![json!({"kind":"chart_focus","title":"图","chart":{"type":"bar"}})];
        assert!(attach_media(
            &schema,
            &chart,
            0,
            &[item("media:7")],
            MediaInsertMode::Convert
        )
        .is_err());
        let table = vec![json!({
            "kind": "table_focus",
            "title": "表",
            "table": {"columns": ["列"], "rows": [["值"]]}
        })];
        assert!(attach_media(
            &schema,
            &table,
            0,
            &[item("media:7")],
            MediaInsertMode::Convert
        )
        .is_err());
        let quote = vec![json!({
            "kind": "quote_focus",
            "title": "引文",
            "quote": {"text": "少即是多。"}
        })];
        assert!(attach_media(
            &schema,
            &quote,
            0,
            &[item("media:7")],
            MediaInsertMode::Convert
        )
        .is_err());
    }

    #[test]
    fn spotlight_conversion_migrates_image_and_gallery() {
        let schema = schema();
        let deck = vec![json!({
            "kind":"spotlight",
            "title":"聚焦",
            "image":"media:1",
            "images":["media:2","media:1"],
            "panels":[{"title":"背景","body":"说明"}],
        })];
        let (edit, report) = attach_media(
            &schema,
            &deck,
            0,
            &[item("media:3")],
            MediaInsertMode::Convert,
        )
        .expect("convert");
        assert!(report.converted);
        let refs: Vec<&str> = edit.deck[0]["media_items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["reference"].as_str())
            .collect();
        assert_eq!(refs, vec!["media:1", "media:2", "media:3"]);
    }

    #[test]
    fn remove_and_move_keep_the_page_active() {
        let deck = deck();
        let edit = remove_media(&deck, 2, 0).expect("remove");
        assert_eq!(edit.deck[2]["media_items"].as_array().unwrap().len(), 0);
        assert_eq!(edit.active, 2);
        assert!(remove_media(&deck, 2, 1).is_none());

        let mut two = deck;
        two[2]["media_items"] = json!([
            {"reference":"media:1","caption":""},
            {"reference":"media:2","caption":""},
        ]);
        let edit = move_media(&two, 2, 0, 1).expect("move");
        assert_eq!(edit.deck[2]["media_items"][0]["reference"], "media:2");
        assert_eq!(edit.deck[2]["media_items"][1]["reference"], "media:1");
    }

    #[test]
    fn split_creates_one_page_per_image_and_only_the_head_keeps_text() {
        let mut deck = deck();
        deck[2]["media_items"] = json!([
            {"reference":"media:1","caption":"a"},
            {"reference":"media:2","caption":"b"},
            {"reference":"media:3","caption":"c"},
        ]);
        let edit = split_media_pages(&deck, 2).expect("split");
        assert_eq!(edit.deck.len(), deck.len() + 2);
        assert_eq!(edit.deck[2]["media_items"].as_array().unwrap().len(), 1);
        assert_eq!(edit.deck[2]["points"].as_array().unwrap().len(), 1);
        assert_eq!(edit.deck[3]["media_items"].as_array().unwrap().len(), 1);
        assert!(edit.deck[3]["points"].as_array().unwrap().is_empty());
        assert_eq!(edit.deck[4]["media_items"][0]["reference"], "media:3");
        assert_eq!(edit.active, 2);
    }

    #[test]
    fn usage_finds_media_pages_and_legacy_spotlight_images() {
        let mut deck = deck();
        deck.push(json!({
            "kind":"spotlight",
            "title":"聚焦",
            "image":"media:8",
            "images":["media:9"],
        }));
        assert_eq!(media_usage(&deck, "media:1"), vec![2]);
        assert_eq!(media_usage(&deck, "media:8"), vec![4]);
        assert_eq!(media_usage(&deck, "media:9"), vec![4]);
        assert!(media_usage(&deck, "media:99").is_empty());
    }

    #[test]
    fn media_count_sums_manual_images_and_ignores_empty_references() {
        let deck = deck();
        assert_eq!(media_count(&deck), 1);
        let mut two_pages = deck;
        two_pages[1]["media_items"] = json!([
            {"reference":"media:2","caption":""},
            {"reference":"  ","caption":"empty"},
        ]);
        assert_eq!(media_count(&two_pages), 2);
        assert_eq!(media_count(&[]), 0);
    }
}

// ---------------------------------------------------------------------------
// 自动图文版式：按图片像素尺寸与页面文字量选构图
// ---------------------------------------------------------------------------

/// 一张图在页面上的可用像素（来自素材库；缺尺寸时按 1280×720 估）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
        }
    }
}

/// `media.typ` 的候选构图（与 `media_layout` 取值一致）。
const HORIZONTAL_LAYOUTS: [&str; 2] = ["right", "left"];

/// 每张图在某个构图下能显示多大。
///
/// 版式几何按 CSS px 近似（画布 1280/2560/3840 × 720，减去 frame 边距；`media` 页是
/// `lead: false`，正文上还有一行标题）。图片按 `object-contain` 缩放，**不放大**超过
/// 原始像素——这正是"按分辨率选版式"的意义：小截图放进通栏只会更小，高分辨率图放
/// 侧栏反而能占满高度。
fn displayed_area(layout: &str, images: &[ImageSize], aspect: AspectRatio) -> f32 {
    if images.is_empty() {
        return 0.0;
    }
    let canvas_w = aspect.width() as f32;
    let body_w = (canvas_w - 84.0).max(320.0);
    let body_h: f32 = (720.0f32 - 102.0 - 104.0).max(240.0);
    let wide = aspect != AspectRatio::Ratio16x9;

    let (media_w, media_h) = match layout {
        "top" | "bottom" => (body_w, body_h * 0.55),
        // gallery 没有文字，图片区就是整个正文区。
        "gallery" => (body_w, body_h),
        _ => {
            let text_share = if wide { 4.0 / 12.0 } else { 5.0 / 12.0 };
            let text_w = body_w * text_share;
            (body_w - text_w - 20.0, body_h)
        }
    };

    let gap = 8.0;
    let cells: Vec<(f32, f32)> = if layout == "gallery" && images.len() == 1 {
        vec![(media_w, media_h)]
    } else if wide {
        // media.typ 的超宽分支：所有图一行等高铺开。
        let n = images.len() as f32;
        let cell_w = (media_w - gap * (n - 1.0)) / n;
        vec![(cell_w, media_h); images.len()]
    } else {
        match images.len() {
            1 => vec![(media_w, media_h)],
            2 => {
                let cell_w = (media_w - gap) / 2.0;
                vec![(cell_w, media_h); 2]
            }
            3 => {
                let left_w = (media_w - gap) * 2.0 / 3.0;
                let right_w = media_w - gap - left_w;
                let cell_h = (media_h - gap) / 2.0;
                vec![(left_w, media_h), (right_w, cell_h), (right_w, cell_h)]
            }
            4 => {
                let cell_w = (media_w - gap) / 2.0;
                let cell_h = (media_h - gap) / 2.0;
                vec![(cell_w, cell_h); 4]
            }
            _ => {
                let cell_w = (media_w - gap * 2.0) / 3.0;
                let cell_h = (media_h - gap) / 2.0;
                vec![(cell_w, cell_h); images.len().min(6)]
            }
        }
    };

    images
        .iter()
        .zip(cells.iter().cycle())
        .map(|(image, (cell_w, cell_h))| {
            let scale = (cell_w / image.width as f32)
                .min(cell_h / image.height as f32)
                .min(1.0);
            (image.width as f32 * scale) * (image.height as f32 * scale)
        })
        .sum()
}

/// 选一个让图片总面积最大、且文字放得下的构图。
///
/// - 没有文字（`text_chars == 0`）→ `gallery`（整页图片）。
/// - 否则在 right / left / top / bottom 里按"图片显示面积"选；面积并列时优先左右分栏
///   （文字与图并排，阅读动线比上下堆叠自然），左右再按页序交替，避免整副牌组每页图
///   都在同一侧。
/// - 图片超过 6 张时只算前 6 张（`media` 版式一页上限）。
pub fn choose_layout(
    images: &[ImageSize],
    text_chars: usize,
    aspect: AspectRatio,
    page_index: usize,
) -> &'static str {
    if images.is_empty() {
        return "gallery";
    }
    let images = &images[..images.len().min(MAX_MEDIA_PER_PAGE)];
    if text_chars == 0 {
        return "gallery";
    }

    let side = HORIZONTAL_LAYOUTS[page_index % 2];
    let candidates = [
        (side, displayed_area(side, images, aspect)),
        ("top", displayed_area("top", images, aspect)),
        ("bottom", displayed_area("bottom", images, aspect)),
    ];
    let max = candidates
        .iter()
        .map(|(_, area)| *area)
        .fold(0.0f32, f32::max);
    // 面积几乎一样时用候选顺序（左右分栏优先），不为了极小的差异改成上下堆叠。
    for (layout, area) in candidates {
        if area >= max * 0.98 {
            return layout;
        }
    }
    side
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn img(width: u32, height: u32) -> ImageSize {
        ImageSize::new(width, height)
    }

    #[test]
    fn empty_images_fall_back_to_gallery() {
        assert_eq!(
            choose_layout(&[], 100, AspectRatio::Ratio32x9, 3),
            "gallery"
        );
    }

    #[test]
    fn textless_page_uses_gallery() {
        let images = [img(1280, 720)];
        assert_eq!(
            choose_layout(&images, 0, AspectRatio::Ratio32x9, 4),
            "gallery"
        );
    }

    #[test]
    fn a_portrait_screenshot_goes_beside_the_text() {
        // Reddit 截图 908×1502：通栏只有 0.19 倍，侧栏能占满正文高度。
        let images = [img(908, 1502)];
        assert_eq!(
            choose_layout(&images, 240, AspectRatio::Ratio32x9, 4),
            "right"
        );
    }

    #[test]
    fn a_high_resolution_landscape_goes_beside_the_text() {
        // Polymarket 2880×1800：侧栏比通栏大得多。
        let images = [img(2880, 1800)];
        assert_eq!(
            choose_layout(&images, 300, AspectRatio::Ratio32x9, 8),
            "right"
        );
    }

    #[test]
    fn two_screenshots_share_the_side_pane() {
        let images = [img(1920, 1440), img(1280, 729)];
        assert_eq!(
            choose_layout(&images, 260, AspectRatio::Ratio32x9, 10),
            "right"
        );
    }

    #[test]
    fn the_side_alternates_with_the_page_index() {
        let images = [img(1280, 720)];
        assert_eq!(
            choose_layout(&images, 120, AspectRatio::Ratio32x9, 4),
            "right"
        );
        assert_eq!(
            choose_layout(&images, 120, AspectRatio::Ratio32x9, 5),
            "left"
        );
    }

    #[test]
    fn tiny_images_still_get_the_larger_side_pane() {
        // 400×300 的截图放进通栏会被放大到 400 宽，侧栏至少还有 400 高。
        let images = [img(400, 300)];
        assert_ne!(
            choose_layout(&images, 200, AspectRatio::Ratio32x9, 2),
            "top"
        );
    }

    #[test]
    fn sixteen_by_nine_keeps_the_same_side_choice() {
        let images = [img(1694, 1973)];
        assert_eq!(
            choose_layout(&images, 200, AspectRatio::Ratio16x9, 6),
            "right"
        );
    }
}
