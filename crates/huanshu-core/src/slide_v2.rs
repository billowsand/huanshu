//! Slide wire format v2 (`layout` + `elements[]`) and its lossless mapping to
//! the legacy v1 shape (`kind` + per-kind fields).
//!
//! P2 keeps the core's internal `SlideBlueprint` (still field-based) as the
//! generation/editor representation for one more phase, so the *storage* format
//! can move to v2 without rewriting every consumer at once. This module is the
//! single place that knows both shapes:
//!
//! * [`migrate`] turns a v1 page into v2 (storage, `.keynn`, new saves);
//! * [`to_legacy`] projects a v2 page back to v1 so the Typst renderer and the
//!   editor keep working until P3 switches them to `elements[]`.
//!
//! The round-trip is verified against every page of
//! `fixtures/all-layout-blueprints.json`: `to_legacy(migrate(x)) == x`.

use serde_json::{json, Map, Value};

/// v2 page schema version, written on every migrated/new page.
pub const SCHEMA_VERSION: u8 = 2;

/// Page-level fields shared by every layout. Everything else belongs to an
/// element payload.
pub const PAGE_FIELDS: &[&str] = &[
    "title",
    "subtitle",
    "section",
    "badge",
    "accent",
    "label",
    "label_tone",
    "note",
    "footer",
    "takeaway",
    "badges",
    "summary",
    "aspect_ratio",
];

/// A v2 page: page fields + a frame id + the elements the frame places.
pub fn is_v2(value: &Value) -> bool {
    value.get("layout").is_some() && value.get("elements").is_some()
}

/// Migrate a v1 page (`kind` + per-kind fields) to v2.
///
/// Unknown kinds (old `infographic`, hand-edited JSON) degrade to a `full`
/// page with a `list` element built from `points`/`key_points`; the page is
/// never dropped and non-empty text is never silently discarded.
pub fn migrate(slide: &Value) -> Value {
    if is_v2(slide) {
        return slide.clone();
    }
    let kind = slide.get("kind").and_then(Value::as_str).unwrap_or("");
    if is_preset_layout(kind) {
        return migrate_preset(slide, kind);
    }
    // Unknown legacy kind: keep the page and its prose rather than dropping
    // it. This mirrors `de_slide_kind` (unknown kind -> cover) but keeps the
    // body, which the cover fallback would lose.
    let items = if arr(slide, "points").as_array().is_some_and(|a| !a.is_empty()) {
        arr(slide, "points")
    } else {
        arr(slide, "key_points")
    };
    with_page(slide, "full", vec![list("main", "bullets", items)])
}

/// Build a preset page from [`crate::layout_map::preset_elements`].
///
/// The map owns *what* the layout reads (slot, type, variant, source field);
/// [`build_preset_element`] only moves payloads out of the v1 flat fields.
fn migrate_preset(slide: &Value, layout: &str) -> Value {
    let elements = crate::layout_map::preset_elements(layout)
        .iter()
        .filter(|spec| spec.required || !source_is_empty(slide, spec.source))
        .map(|spec| build_preset_element(layout, spec, slide))
        .collect();
    with_page(slide, layout, elements)
}

fn source_is_empty(slide: &Value, source: &str) -> bool {
    match slide.get(source) {
        None | Some(Value::Null) => true,
        Some(Value::Array(items)) => items.is_empty(),
        Some(Value::Object(map)) => map.is_empty(),
        _ => false,
    }
}

fn build_preset_element(
    layout: &str,
    spec: &crate::layout_map::PresetElement,
    slide: &Value,
) -> Value {
    match spec.kind {
        "cards" => cards(spec.slot, spec.variant.unwrap_or("grid"), arr(slide, spec.source)),
        "list" => list(spec.slot, spec.variant.unwrap_or("bullets"), arr(slide, spec.source)),
        "timeline" => element("timeline", spec.slot, json!({ "events": arr(slide, spec.source) })),
        "steps" => element(
            "steps",
            spec.slot,
            json!({
                "direction": slide.get("direction").cloned().unwrap_or(json!("horizontal")),
                "steps": arr(slide, spec.source),
            }),
        ),
        "phases" => element("phases", spec.slot, json!({ "phases": arr(slide, spec.source) })),
        "compare" => element("compare", spec.slot, compare_payload(slide.get(spec.source))),
        "swot" => element("swot", spec.slot, swot_payload(slide.get(spec.source))),
        "stats" => element("stats", spec.slot, json!({ "stats": arr(slide, spec.source) })),
        "chart" => element(
            "chart",
            spec.slot,
            json!({ "chart": slide.get(spec.source).cloned().unwrap_or(Value::Null) }),
        ),
        "table" => element(
            "table",
            spec.slot,
            json!({ "table": slide.get(spec.source).cloned().unwrap_or(Value::Null) }),
        ),
        "quote" => element(
            "quote",
            spec.slot,
            json!({ "quote": slide.get(spec.source).cloned().unwrap_or(Value::Null) }),
        ),
        "example" => element(
            "example",
            spec.slot,
            json!({
                "title": slide.get("example_title").cloned().unwrap_or(Value::Null),
                "body": slide.get("example_body").cloned().unwrap_or(Value::Null),
                "ranking_title": slide.get("ranking_title").cloned().unwrap_or(Value::Null),
                "ranking": arr(slide, spec.source),
            }),
        ),
        "layers" => element(
            "layers",
            spec.slot,
            json!({
                "title": slide.get("layers_title").cloned().unwrap_or(Value::Null),
                "layers": arr(slide, spec.source),
            }),
        ),
        "panels" => element(
            "panels",
            spec.slot,
            json!({
                "panels": arr(slide, spec.source),
                "side_width": slide.get("side_width").cloned().unwrap_or(Value::Null),
            }),
        ),
        // Spotlight treats its media element as an image carousel (legacy
        // `images`), while the media layout reads `media_items` + `layout`.
        "media" if layout == "spotlight" => element(
            "media",
            spec.slot,
            json!({
                "media_items": arr(slide, "images"),
                "images": arr(slide, "images"),
                "image": slide.get("image").cloned().unwrap_or(Value::Null),
                "placeholder": slide.get("placeholder").cloned().unwrap_or(Value::Null),
                "layout": "left",
            }),
        ),
        "media" => element(
            "media",
            spec.slot,
            json!({
                "media_items": arr(slide, "media_items"),
                "layout": slide.get("media_layout").cloned().unwrap_or(json!("auto")),
                "placeholder": slide.get("placeholder").cloned().unwrap_or(Value::Null),
            }),
        ),
        _ => element(spec.kind, spec.slot, json!({})),
    }
}

/// Migrate a whole deck (`Vec<SlideBlueprint>` JSON) to v2.
pub fn migrate_deck(value: &Value) -> Value {
    match value.as_array() {
        Some(slides) => Value::Array(slides.iter().map(migrate).collect()),
        None => value.clone(),
    }
}

/// Project a whole v2 deck back to the legacy shape.
pub fn deck_to_legacy(value: &Value) -> Value {
    match value.as_array() {
        Some(slides) => Value::Array(slides.iter().map(to_legacy).collect()),
        None => value.clone(),
    }
}

/// A deck for the editor: preset pages become their legacy form (the existing
/// per-kind forms), while generic `layout + elements[]` pages stay v2 and are
/// edited by the element panel.
pub fn editor_deck(value: &Value) -> Value {
    match value.as_array() {
        Some(slides) => Value::Array(
            slides
                .iter()
                .map(|slide| {
                    let preset = is_v2(slide)
                        && slide
                            .get("layout")
                            .and_then(Value::as_str)
                            .is_some_and(is_preset_layout);
                    if preset { to_legacy(slide) } else { slide.clone() }
                })
                .collect(),
        ),
        None => value.clone(),
    }
}

/// `migrate_deck` for the JSON strings the project/storage layer passes around.
pub fn migrate_deck_json(text: &str) -> Result<String, serde_json::Error> {
    let value: Value = serde_json::from_str(text)?;
    serde_json::to_string(&migrate_deck(&value))
}

/// `deck_to_legacy` for readers that still deserialize `Vec<SlideBlueprint>`.
pub fn legacy_deck_json(text: &str) -> Result<String, serde_json::Error> {
    let value: Value = serde_json::from_str(text)?;
    serde_json::to_string(&deck_to_legacy(&value))
}

/// Read a stored deck (v1 or v2) into the legacy internal representation.
///
/// The Typst renderer, the editor and the generation pipeline still read the
/// flat fields until P3; this is the one entry point every reader should use.
pub fn parse_deck(text: &str) -> Result<Vec<crate::types::SlideBlueprint>, serde_json::Error> {
    let value: Value = serde_json::from_str(text)?;
    serde_json::from_value(deck_to_legacy(&value))
}

/// Structural checks for a v2 page, independent of the legacy contract.
///
/// This is the v2 half of the contract: page fields, the frame id, and each
/// element's own required payload. Until the editor writes v2 directly it is
/// used by tests and by the migration audit.
pub fn problems(slide: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(layout) = slide.get("layout").and_then(Value::as_str) else {
        errors.push("layout 不能为空".to_string());
        return errors;
    };
    let slots = frame_slots(layout);
    if slots.is_empty() && !matches!(layout, "cover" | "closing") {
        errors.push(format!("未知 layout：{layout}"));
        return errors;
    }
    if slide
        .get("title")
        .and_then(Value::as_str)
        .is_none_or(|title| title.trim().is_empty())
    {
        errors.push("title 不能为空".to_string());
    }
    let Some(elements) = slide.get("elements").and_then(Value::as_array) else {
        errors.push("elements 必须是数组".to_string());
        return errors;
    };
    if !matches!(layout, "cover" | "closing") && elements.is_empty() {
        errors.push(format!("{layout} 至少需要一个元素"));
    }
    let mut used: std::collections::BTreeMap<&str, usize> = Default::default();
    // A preset layout is the old one-element-per-type composition; its Typst
    // adapter (`frames/preset.typ`) projects the first element of each type and
    // would silently drop a duplicate. Generic frames (`full` / `split` /
    // `stack` / `grid`) place every element, so only presets are restricted.
    let mut seen_types: std::collections::BTreeMap<&str, usize> = Default::default();
    for (index, element) in elements.iter().enumerate() {
        let kind = element.get("type").and_then(Value::as_str).unwrap_or("");
        let path = format!("elements[{index}]");
        if kind.is_empty() {
            errors.push(format!("{path}.type 不能为空"));
            continue;
        }
        if !ELEMENT_TYPES.contains(&kind) {
            errors.push(format!("{path}.type 未知：{kind}"));
            continue;
        }
        if is_preset_layout(layout) {
            if let Some(first) = seen_types.insert(kind, index) {
                errors.push(format!(
                    "{path}.type 与 elements[{first}] 重复：{layout} 每种元素只能有一个"
                ));
            }
            let slot = element.get("slot").and_then(Value::as_str).unwrap_or("main");
            let specs = crate::layout_map::preset_elements(layout);
            if let Some(spec) = specs.iter().find(|spec| spec.kind == kind && spec.slot == slot) {
                // Presets force the variant in Typst; a mismatched payload also
                // makes `to_legacy` (which looks elements up by variant) lose
                // the content, so require the mapped variant.
                if let (Some(expected), actual) = (
                    spec.variant,
                    element.get("variant").and_then(Value::as_str),
                ) {
                    if actual != Some(expected) {
                        errors.push(format!(
                            "{path}.variant 应为 {expected}：{layout} 固定该变体"
                        ));
                    }
                }
            } else if let Some(spec) = specs.iter().find(|spec| spec.kind == kind) {
                errors.push(format!(
                    "{path}.slot 不适用于 {layout}：{slot}（{kind} 应放在 {}）",
                    spec.slot
                ));
            } else {
                errors.push(format!(
                    "{path}.type 不适用于 {layout}：{kind}（该版式不读取此元素）"
                ));
            }
            element_problems(kind, element, &path, &mut errors);
            continue;
        }
        let slot = element.get("slot").and_then(Value::as_str).unwrap_or("main");
        if !slots.contains(&slot) {
            errors.push(format!("{path}.slot 不适用于 {layout}：{slot}"));
        } else {
            let count = used.entry(slot).or_default();
            *count += 1;
            if *count > slot_capacity(layout, slot) {
                errors.push(format!("{path}.slot 超出容量：{slot}"));
            }
        }
        element_problems(kind, element, &path, &mut errors);
    }
    errors
}

const ELEMENT_TYPES: &[&str] = &[
    "stats", "chart", "media", "cards", "list", "timeline", "steps", "phases", "compare", "swot",
    "layers", "panels", "example", "table", "quote",
];

/// The 22 legacy compositions. A v2 page with one of these ids renders through
/// the matching legacy layout (one adapter reconstructs its flat fields), so
/// old decks keep their exact geometry while new pages can use the generic
/// `full` / `split` / `stack` / `grid` frames.
///
/// The list lives next to the element map in [`crate::layout_map`]; this is a
/// re-export so the public `slide_v2::PRESET_LAYOUTS` path keeps working.
pub use crate::layout_map::PRESET_LAYOUTS;

pub fn is_preset_layout(layout: &str) -> bool {
    PRESET_LAYOUTS.contains(&layout)
}

/// The slots a frame can place elements in. Generic frames own their slot
/// names (`full` has only `main`; `grid` gives every element its own `cell`);
/// preset layouts reuse the legacy `main` / `side` split.
pub fn frame_slots(layout: &str) -> &'static [&'static str] {
    if is_preset_layout(layout) {
        return &["main", "side"];
    }
    match layout {
        "full" => &["main"],
        "split" => &["main", "side"],
        "stack" => &["main", "top", "bottom"],
        "grid" => &["cell"],
        _ => &[],
    }
}

fn slot_capacity(layout: &str, slot: &str) -> usize {
    match (layout, slot) {
        // One element per cell: `frames/grid.typ` maps every `cell` element to
        // its own tile, so the slot itself is not a shared container.
        ("grid", "cell") => usize::MAX,
        ("split", "side") => 2,
        ("stack", "top" | "bottom") => 2,
        _ => 4,
    }
}

/// Deterministic slot assignment when the editor switches a page to `layout`.
///
/// Elements alternate between the frame's slots (main first) so that clicking
/// 「左右」 on a two-element page immediately yields a main/side composition
/// instead of leaving every element in `main`. Per-slot capacity is respected
/// while there is room; if the page has more elements than the frame can place,
/// the preferred slot is used anyway and [`problems`] reports the overflow.
pub fn layout_slots(layout: &str, count: usize) -> Vec<&'static str> {
    let slots = frame_slots(layout);
    if slots.len() <= 1 {
        let only = slots.first().copied().unwrap_or("main");
        return vec![only; count];
    }
    let order: &[&'static str] = match layout {
        "split" => &["main", "side"],
        // Main first, then the bands (bottom is where an added element usually
        // belongs: a list under a headline/stat row).
        "stack" => &["main", "bottom", "top"],
        _ => slots,
    };
    let mut used: std::collections::BTreeMap<&str, usize> = Default::default();
    (0..count)
        .map(|index| {
            let preferred = order[index % order.len()];
            let slot = std::iter::once(preferred)
                .chain(order.iter().copied())
                .find(|slot| used.get(*slot).copied().unwrap_or(0) < slot_capacity(layout, slot))
                .unwrap_or(preferred);
            *used.entry(slot).or_default() += 1;
            slot
        })
        .collect()
}

/// The slot a newly added element goes to: fill the non-main slots first (the
/// narrow side column, then the bands), then `main`. Multi-element frames all
/// have a main slot; single-slot frames return their only slot.
pub fn slot_for_new_element(layout: &str, elements: &[Value]) -> &'static str {
    let slots = frame_slots(layout);
    if slots.len() <= 1 {
        return slots.first().copied().unwrap_or("main");
    }
    let order: &[&'static str] = match layout {
        "split" => &["side", "main"],
        "stack" => &["bottom", "top", "main"],
        _ => slots,
    };
    let count = |slot: &str| {
        elements
            .iter()
            .filter(|element| {
                element.get("slot").and_then(Value::as_str).unwrap_or("main") == slot
            })
            .count()
    };
    for slot in order {
        if count(slot) < slot_capacity(layout, slot) {
            return slot;
        }
    }
    order.first().copied().unwrap_or("main")
}

/// A valid, minimal element payload for a v2 combination page.
///
/// The defaults live here (not in the native editor) because they are part of
/// the v2 payload contract: changing a required field must change this once,
/// together with [`problems`] and the Typst renderer.
pub fn default_element(kind: &str, slot: &str) -> Value {
    match kind {
        "stats" => json!({"type": "stats", "slot": slot, "stats": [
            {"value": "42", "unit": "%", "label": "关键指标", "tone": "blue"}
        ]}),
        "chart" => json!({"type": "chart", "slot": slot, "chart": {
            "type": "bar", "title": "图表标题",
            "data": [{"x": "A", "y": 10}, {"x": "B", "y": 20}],
            "encoding": {"x": "x", "y": "y"}, "source": "user_input"
        }}),
        "table" => json!({"type": "table", "slot": slot, "table": {
            "columns": ["列一", "列二"],
            "rows": [["A", "1"], ["B", "2"]],
            "align": ["left", "right"]
        }}),
        "quote" => json!({"type": "quote", "slot": slot, "quote": {
            "text": "引文正文",
            "attribution": "作者 / 出处"
        }}),
        "cards" => json!({"type": "cards", "slot": slot, "variant": "grid", "cards": [
            {"title": "卡片标题", "body": "一句话说明", "tone": "blue"}
        ]}),
        "list" => json!({"type": "list", "slot": slot, "variant": "bullets", "items": [
            {"title": "要点", "body": "说明"}
        ]}),
        "timeline" => json!({"type": "timeline", "slot": slot, "events": [
            {"date": "第 1 周", "title": "里程碑", "body": "说明"}
        ]}),
        "steps" => json!({"type": "steps", "slot": slot, "direction": "horizontal", "steps": [
            {"title": "步骤", "body": "说明"}
        ]}),
        "phases" => json!({"type": "phases", "slot": slot, "phases": [
            {"phase": "Phase 1", "title": "阶段", "steps": [{"label": "动作", "desc": "说明"}]}
        ]}),
        "compare" => json!({"type": "compare", "slot": slot,
            "left": {"title": "左侧", "items": [{"label": "A"}]},
            "right": {"title": "右侧", "items": [{"label": "B"}]}
        }),
        "swot" => json!({"type": "swot", "slot": slot, "quadrants": [
            {"key": "strengths", "title": "优势", "items": ["要点"]},
            {"key": "weaknesses", "title": "劣势", "items": ["要点"]},
            {"key": "opportunities", "title": "机会", "items": ["要点"]},
            {"key": "threats", "title": "威胁", "items": ["要点"]}
        ]}),
        "layers" => json!({"type": "layers", "slot": slot, "layers": [
            {"title": "层", "meta": "说明", "tone": "blue"}
        ]}),
        "panels" => json!({"type": "panels", "slot": slot, "panels": [
            {"title": "面板", "kind": "text", "body": "说明"}
        ]}),
        "media" => json!({"type": "media", "slot": slot, "media_items": []}),
        "example" => json!({"type": "example", "slot": slot,
            "title": "例证", "body": "说明", "ranking": []
        }),
        _ => json!({"type": "list", "slot": slot, "variant": "bullets", "items": []}),
    }
}

fn element_problems(kind: &str, element: &Value, path: &str, errors: &mut Vec<String>) {
    let array = |key: &str| element.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let object = |key: &str| element.get(key).is_some_and(Value::is_object);
    let (key, what) = match kind {
        "stats" => ("stats", "数字块"),
        "cards" => ("cards", "卡片"),
        "list" => ("items", "条目"),
        "timeline" => ("events", "事件"),
        "steps" => ("steps", "步骤"),
        "phases" => ("phases", "阶段"),
        "layers" => ("layers", "分层"),
        "panels" => ("panels", "面板"),
        "media" => ("media_items", "图片"),
        "chart" => ("chart", "图表"),
        "table" => ("table", "表格"),
        "quote" => ("quote", "引文"),
        "compare" => ("left", "左侧"),
        "swot" => ("quadrants", "象限"),
        "example" => ("ranking", "排名"),
        _ => return,
    };
    if kind == "chart" {
        if element.get(key).is_none_or(Value::is_null) {
            errors.push(format!("{path}.chart 不能为空"));
        }
    } else if kind == "table" {
        let Some(table) = element.get("table").filter(|value| value.is_object()) else {
            errors.push(format!("{path}.table 不能为空"));
            return;
        };
        let columns = table
            .get("columns")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let rows = table
            .get("rows")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if columns == 0 {
            errors.push(format!("{path}.table.columns 不能为空"));
        }
        if rows.is_empty() {
            errors.push(format!("{path}.table.rows 不能为空"));
        }
        for (index, row) in rows.iter().enumerate() {
            if row.as_array().map_or(0, Vec::len) != columns {
                errors.push(format!(
                    "{path}.table.rows[{index}] 的单元格数与 columns 不一致"
                ));
            }
        }
    } else if kind == "quote" {
        let Some(quote) = element.get("quote").filter(|value| value.is_object()) else {
            errors.push(format!("{path}.quote 不能为空"));
            return;
        };
        let text = quote.get("text").and_then(Value::as_str).unwrap_or("");
        if text.trim().is_empty() {
            errors.push(format!("{path}.quote.text 不能为空"));
        }
    } else if kind == "compare" {
        if !object("left") || !object("right") {
            errors.push(format!("{path}.compare 需要 left / right"));
        }
    } else if kind == "swot" {
        if array("quadrants") != 4 {
            errors.push(format!("{path}.swot 需要恰好 4 个象限"));
        }
    } else if kind == "example" {
        if element.get("title").is_none()
            && element.get("body").is_none()
            && array("ranking") == 0
        {
            errors.push(format!("{path}.example 没有内容"));
        }
    } else if array(key) == 0 && kind != "media" {
        errors.push(format!("{path}.{key} 不能为空（{what}）"));
    }
}

/// Project a v2 page back to the v1 shape so the Typst layouts and the editor
/// can keep reading `kind` + flat fields until P3.
pub fn to_legacy(slide: &Value) -> Value {
    if !is_v2(slide) {
        return slide.clone();
    }
    let layout = slide.get("layout").and_then(Value::as_str).unwrap_or("full");
    let elements = slide
        .get("elements")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let (kind, payload) = if is_preset_layout(layout) {
        (layout, preset_fields(layout, &elements))
    } else {
        legacy_shape(layout, &elements)
    };
    let mut out = Map::new();
    out.insert("kind".into(), json!(kind));
    for field in PAGE_FIELDS {
        if let Some(value) = slide.get(*field) {
            out.insert((*field).to_string(), value.clone());
        }
    }
    if let Value::Object(payload) = payload {
        for (key, value) in payload {
            out.insert(key, value);
        }
    }
    Value::Object(out)
}

/// Flat fields for a preset layout: the inverse of the `migrate` arms above.
fn preset_fields(layout: &str, elements: &[Value]) -> Value {
    match layout {
        "overview" => json!({ "overview_items": find_cards(elements, "agenda") }),
        "section_intro" => json!({ "cards": find_cards(elements, "agenda") }),
        "feature_grid" => json!({ "cards": find_cards(elements, "grid") }),
        "outcome_grid" => json!({ "cards": find_cards(elements, "outcome") }),
        "issue_stack" => json!({ "cards": find_cards(elements, "stack") }),
        "section_list" => json!({ "list_items": arr_of(find_type(elements, "list"), "items") }),
        "center_grid" => json!({ "center_items": find_cards(elements, "icon") }),
        "timeline" => json!({
            "timeline_events": arr_of(find_type(elements, "timeline"), "events"),
        }),
        "step_flow" => {
            let steps = find_type(elements, "steps");
            json!({
                "direction": steps
                    .and_then(|e| e.get("direction"))
                    .cloned()
                    .unwrap_or(json!("horizontal")),
                "steps": arr_of(steps, "steps"),
            })
        }
        "process" => json!({ "phases": arr_of(find_type(elements, "phases"), "phases") }),
        "compare" => json!({
            "compare_data": find_type(elements, "compare").map(compare_data).unwrap_or_else(|| json!({})),
        }),
        "swot" => json!({
            "swot_data": find_type(elements, "swot").map(swot_data).unwrap_or_else(|| json!({})),
        }),
        "stat_board" => json!({ "stats": arr_of(find_type(elements, "stats"), "stats") }),
        "chart_focus" => json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "chart": find_type(elements, "chart")
                .and_then(|e| e.get("chart"))
                .cloned()
                .unwrap_or(Value::Null),
        }),
        "table_focus" => json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "table": find_type(elements, "table")
                .and_then(|e| e.get("table"))
                .cloned()
                .unwrap_or(Value::Null),
        }),
        "quote_focus" => json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "quote": find_type(elements, "quote")
                .and_then(|e| e.get("quote"))
                .cloned()
                .unwrap_or(Value::Null),
        }),
        "focus_example" => {
            let example = find_type(elements, "example");
            json!({
                "points": arr_of(find_type(elements, "list"), "items"),
                "example_title": example.and_then(|e| e.get("title")).cloned().unwrap_or(Value::Null),
                "example_body": example.and_then(|e| e.get("body")).cloned().unwrap_or(Value::Null),
                "ranking_title": example.and_then(|e| e.get("ranking_title")).cloned().unwrap_or(Value::Null),
                "ranking": arr_of(example, "ranking"),
            })
        }
        "split_layers" => {
            let layers = find_type(elements, "layers");
            json!({
                "left_items": arr_of(find_type(elements, "list"), "items"),
                "layers_title": layers.and_then(|e| e.get("title")).cloned().unwrap_or(Value::Null),
                "layers": arr_of(layers, "layers"),
            })
        }
        "spotlight" => {
            let media = find_type(elements, "media");
            let panels = find_type(elements, "panels");
            json!({
                "panels": arr_of(panels, "panels"),
                "side_width": panels.and_then(|e| e.get("side_width")).cloned().unwrap_or(Value::Null),
                "images": media.and_then(|e| e.get("images")).cloned().unwrap_or(json!([])),
                "image": media.and_then(|e| e.get("image")).cloned().unwrap_or(Value::Null),
                "placeholder": media.and_then(|e| e.get("placeholder")).cloned().unwrap_or(Value::Null),
            })
        }
        "media" => {
            let media = find_type(elements, "media");
            json!({
                "media_items": arr_of(media, "media_items"),
                "media_layout": media.and_then(|e| e.get("layout")).cloned().unwrap_or(Value::Null),
                "points": arr_of(find_type(elements, "list"), "items"),
                "placeholder": media.and_then(|e| e.get("placeholder")).cloned().unwrap_or(Value::Null),
            })
        }
        _ => json!({}),
    }
}

/// The legacy `kind` and its flat fields for a v2 frame/element composition.
fn legacy_shape(layout: &str, elements: &[Value]) -> (&'static str, Value) {
    match layout {
        "cover" => ("cover", json!({})),
        "closing" => ("closing", json!({})),
        "overview" => (
            "overview",
            json!({ "overview_items": find_cards(elements, "agenda") }),
        ),
        "section_intro" => (
            "section_intro",
            json!({ "cards": find_cards(elements, "agenda") }),
        ),
        "center" => (
            "center_grid",
            json!({ "center_items": find_cards(elements, "icon") }),
        ),
        "full" => legacy_full(elements),
        "split" => legacy_split(elements),
        "stack" => media_payload(elements, "top"),
        _ => ("feature_grid", json!({ "cards": find_cards(elements, "grid") })),
    }
}

fn legacy_full(elements: &[Value]) -> (&'static str, Value) {
    if let Some(cards) = find_type(elements, "cards") {
        return match cards.get("variant").and_then(Value::as_str).unwrap_or("grid") {
            "outcome" => ("outcome_grid", json!({ "cards": cards.get("cards").cloned().unwrap_or(json!([])) })),
            "stack" => ("issue_stack", json!({ "cards": cards.get("cards").cloned().unwrap_or(json!([])) })),
            "icon" => ("center_grid", json!({ "center_items": cards.get("cards").cloned().unwrap_or(json!([])) })),
            "agenda" => ("overview", json!({ "overview_items": cards.get("cards").cloned().unwrap_or(json!([])) })),
            _ => ("feature_grid", json!({ "cards": cards.get("cards").cloned().unwrap_or(json!([])) })),
        };
    }
    if let Some(list) = find_type(elements, "list") {
        return ("section_list", json!({ "list_items": list.get("items").cloned().unwrap_or(json!([])) }));
    }
    if let Some(timeline) = find_type(elements, "timeline") {
        return ("timeline", json!({ "timeline_events": timeline.get("events").cloned().unwrap_or(json!([])) }));
    }
    if let Some(steps) = find_type(elements, "steps") {
        return ("step_flow", json!({
            "direction": steps.get("direction").cloned().unwrap_or(json!("horizontal")),
            "steps": steps.get("steps").cloned().unwrap_or(json!([])),
        }));
    }
    if let Some(phases) = find_type(elements, "phases") {
        return ("process", json!({ "phases": phases.get("phases").cloned().unwrap_or(json!([])) }));
    }
    if let Some(compare) = find_type(elements, "compare") {
        return ("compare", json!({ "compare_data": compare_data(compare) }));
    }
    if let Some(swot) = find_type(elements, "swot") {
        return ("swot", json!({ "swot_data": swot_data(swot) }));
    }
    if let Some(stats) = find_type(elements, "stats") {
        return ("stat_board", json!({ "stats": stats.get("stats").cloned().unwrap_or(json!([])) }));
    }
    if let Some(table) = find_type(elements, "table") {
        return ("table_focus", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "table": table.get("table").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(quote) = find_type(elements, "quote") {
        return ("quote_focus", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "quote": quote.get("quote").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(media) = find_type(elements, "media") {
        return ("media", json!({
            "media_layout": "gallery",
            "media_items": media.get("media_items").cloned().unwrap_or(json!([])),
            "points": arr_of(find_type(elements, "list"), "items"),
        }));
    }
    ("feature_grid", json!({ "cards": [] }))
}

fn legacy_split(elements: &[Value]) -> (&'static str, Value) {
    if let Some(chart) = find_type(elements, "chart") {
        return ("chart_focus", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "chart": chart.get("chart").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(table) = find_type(elements, "table") {
        return ("table_focus", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "table": table.get("table").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(quote) = find_type(elements, "quote") {
        return ("quote_focus", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "quote": quote.get("quote").cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(example) = find_type(elements, "example") {
        return ("focus_example", json!({
            "points": arr_of(find_type(elements, "list"), "items"),
            "example_title": example.get("title").cloned().unwrap_or(Value::Null),
            "example_body": example.get("body").cloned().unwrap_or(Value::Null),
            "ranking_title": example.get("ranking_title").cloned().unwrap_or(Value::Null),
            "ranking": example.get("ranking").cloned().unwrap_or(json!([])),
        }));
    }
    if let Some(layers) = find_type(elements, "layers") {
        return ("split_layers", json!({
            "left_items": arr_of(find_type(elements, "list"), "items"),
            "layers_title": layers.get("title").cloned().unwrap_or(Value::Null),
            "layers": layers.get("layers").cloned().unwrap_or(json!([])),
        }));
    }
    if let Some(panels) = find_type(elements, "panels") {
        let media = find_type(elements, "media");
        return ("spotlight", json!({
            "panels": panels.get("panels").cloned().unwrap_or(json!([])),
            "side_width": panels.get("side_width").cloned().unwrap_or(Value::Null),
            "images": media.and_then(|m| m.get("images")).cloned().unwrap_or(json!([])),
            "image": media.and_then(|m| m.get("image")).cloned().unwrap_or(Value::Null),
            "placeholder": media.and_then(|m| m.get("placeholder")).cloned().unwrap_or(Value::Null),
        }));
    }
    if let Some(media) = find_type(elements, "media") {
        return ("media", json!({
            "media_layout": media.get("layout").cloned().unwrap_or(Value::Null),
            "media_items": media.get("media_items").cloned().unwrap_or(json!([])),
            "points": arr_of(find_type(elements, "list"), "items"),
            "placeholder": media.get("placeholder").cloned().unwrap_or(Value::Null),
        }));
    }
    ("feature_grid", json!({ "cards": [] }))
}

fn media_payload(elements: &[Value], default_slot: &str) -> (&'static str, Value) {
    let media = find_type(elements, "media");
    let list = find_type(elements, "list");
    let slot = list
        .and_then(|l| l.get("slot"))
        .and_then(Value::as_str)
        .unwrap_or(default_slot);
    let layout = if slot == "bottom" { "bottom" } else { "top" };
    (
        "media",
        json!({
            "media_layout": media
                .and_then(|m| m.get("layout"))
                .cloned()
                .unwrap_or(json!(layout)),
            "media_items": media.and_then(|m| m.get("media_items")).cloned().unwrap_or(json!([])),
            "points": arr_of(list, "items"),
        }),
    )
}

// ── helpers ──────────────────────────────────────────────────────────────────

fn with_page(slide: &Value, layout: &str, elements: Vec<Value>) -> Value {
    let mut map = Map::new();
    map.insert("schema".into(), json!(SCHEMA_VERSION));
    map.insert("layout".into(), json!(layout));
    for field in PAGE_FIELDS {
        if let Some(value) = slide.get(*field) {
            map.insert((*field).to_string(), value.clone());
        }
    }
    map.insert("elements".into(), Value::Array(elements));
    Value::Object(map)
}

fn element(kind: &str, slot: &str, fields: Value) -> Value {
    let mut map = match fields {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    map.insert("type".into(), json!(kind));
    map.insert("slot".into(), json!(slot));
    Value::Object(map)
}

fn cards(slot: &str, variant: &str, cards: Value) -> Value {
    element("cards", slot, json!({ "variant": variant, "cards": cards }))
}

fn list(slot: &str, variant: &str, items: Value) -> Value {
    element("list", slot, json!({ "variant": variant, "items": items }))
}

fn arr(slide: &Value, key: &str) -> Value {
    slide.get(key).cloned().unwrap_or_else(|| json!([]))
}

fn arr_of(element: Option<&Value>, key: &str) -> Value {
    element
        .and_then(|e| e.get(key))
        .cloned()
        .unwrap_or_else(|| json!([]))
}

fn find_type<'a>(elements: &'a [Value], kind: &str) -> Option<&'a Value> {
    elements
        .iter()
        .find(|e| e.get("type").and_then(Value::as_str) == Some(kind))
}

fn find_cards(elements: &[Value], variant: &str) -> Value {
    find_type(elements, "cards")
        .and_then(|cards| {
            (cards.get("variant").and_then(Value::as_str).unwrap_or("grid") == variant)
                .then(|| cards.get("cards").cloned().unwrap_or(json!([])))
        })
        .unwrap_or_else(|| json!([]))
}

fn compare_payload(data: Option<&Value>) -> Value {
    data.cloned().unwrap_or_else(|| json!({}))
}

fn compare_data(element: &Value) -> Value {
    let mut map = Map::new();
    for key in ["mode", "left", "right"] {
        if let Some(value) = element.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    Value::Object(map)
}

fn swot_payload(data: Option<&Value>) -> Value {
    data.cloned().unwrap_or_else(|| json!({}))
}

fn swot_data(element: &Value) -> Value {
    let mut map = Map::new();
    for key in ["quadrants", "strategy"] {
        if let Some(value) = element.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<Value> {
        let raw = include_str!("../../../fixtures/all-layout-blueprints.json");
        serde_json::from_str(raw).expect("fixture deck")
    }

    /// Compare shapes, not serialization noise: `null` and `[]` mean "absent"
    /// in the legacy wire format, so a migrated page may carry them explicitly.
    fn normalize(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let mut out = Map::new();
                for (key, child) in map {
                    let child = normalize(child);
                    if child.is_null() {
                        continue;
                    }
                    if matches!(&child, Value::Array(items) if items.is_empty()) {
                        continue;
                    }
                    out.insert(key.clone(), child);
                }
                Value::Object(out)
            }
            Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
            _ => value.clone(),
        }
    }

    #[test]
    fn every_fixture_slide_round_trips_through_v2() {
        for slide in fixture() {
            let kind = slide.get("kind").and_then(Value::as_str).unwrap_or("?");
            let v2 = migrate(&slide);
            assert_eq!(v2["schema"], json!(SCHEMA_VERSION), "{kind}");
            assert!(v2.get("kind").is_none(), "v2 must not carry kind: {kind}");
            assert!(v2["elements"].is_array(), "{kind}");
            let back = to_legacy(&v2);
            assert_eq!(
                normalize(&back),
                normalize(&slide),
                "round-trip changed the page: {kind}"
            );
        }
    }

    #[test]
    fn migration_is_idempotent() {
        for slide in fixture() {
            let once = migrate(&slide);
            let twice = migrate(&once);
            assert_eq!(once, twice);
        }
    }

    #[test]
    fn every_page_has_a_known_frame_and_known_elements() {
        const LAYOUTS: &[&str] = &[
            "full", "split", "stack", "grid", "cover", "overview", "section_intro", "center",
            "closing",
        ];
        const ELEMENTS: &[&str] = &[
            "stats", "chart", "media", "cards", "list", "timeline", "steps", "phases", "compare",
            "swot", "layers", "panels", "example", "table", "quote",
        ];
        for slide in fixture() {
            let v2 = migrate(&slide);
            let layout = v2["layout"].as_str().unwrap();
            assert!(
                LAYOUTS.contains(&layout) || is_preset_layout(layout),
                "unknown layout {layout}"
            );
            for element in v2["elements"].as_array().unwrap() {
                let kind = element["type"].as_str().unwrap();
                assert!(ELEMENTS.contains(&kind), "unknown element {kind}");
            }
        }
    }

    #[test]
    fn deck_round_trips_and_string_helpers_agree() {
        let deck = Value::Array(fixture());
        let v2 = migrate_deck(&deck);
        assert_eq!(v2.as_array().unwrap().len(), deck.as_array().unwrap().len());
        let back = deck_to_legacy(&v2);
        assert_eq!(normalize(&back), normalize(&deck));

        let text = serde_json::to_string(&deck).unwrap();
        let migrated = migrate_deck_json(&text).unwrap();
        let projected = legacy_deck_json(&migrated).unwrap();
        let projected: Value = serde_json::from_str(&projected).unwrap();
        assert_eq!(normalize(&projected), normalize(&deck));
    }

    #[test]
    fn every_migrated_page_passes_the_v2_contract() {
        for slide in fixture() {
            let v2 = migrate(&slide);
            assert!(
                problems(&v2).is_empty(),
                "{}: {:?}",
                slide["kind"],
                problems(&v2)
            );
        }
    }

    #[test]
    fn the_v2_contract_rejects_broken_pages() {
        let cases = [
            json!({"layout": "full", "elements": [{"type": "cards", "cards": []}]}),
            json!({"layout": "nope", "title": "x", "elements": []}),
            json!({"layout": "split", "title": "x", "elements": [
                {"type": "chart", "slot": "overview", "chart": {"type": "bar"}}
            ]}),
            json!({"layout": "full", "title": "x", "elements": [{"type": "swot", "quadrants": []}]}),
            json!({"layout": "full", "title": "x", "elements": [{"type": "stats", "stats": []}]}),
        ];
        for case in cases {
            assert!(!problems(&case).is_empty(), "should fail: {case}");
        }
    }

    /// The fixture the Typst render test uses must also satisfy the editor's
    /// contract — in particular, a multi-cell `grid` page (one element per
    /// cell) is valid and must not be rejected on save.
    #[test]
    fn the_shipped_combo_fixture_passes_the_v2_contract() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../slide-typst/tests/fixtures/v2-combos.json"
        );
        let text = std::fs::read_to_string(path).unwrap();
        let deck: Value = serde_json::from_str(&text).unwrap();
        for slide in deck.as_array().unwrap() {
            assert!(
                problems(slide).is_empty(),
                "{}: {:?}",
                slide["title"],
                problems(slide)
            );
        }
    }

    #[test]
    fn grid_pages_place_one_element_per_cell() {
        // `frames/grid.typ` gives every `cell` element its own tile, so four
        // stats are valid; a per-slot capacity of one would reject the shipped
        // `v2-combos.json` fixture.
        let page = json!({
            "layout": "grid",
            "title": "四个数字",
            "elements": [
                {"type": "stats", "slot": "cell", "stats": [{"value": "12", "label": "规则"}]},
                {"type": "stats", "slot": "cell", "stats": [{"value": "64%", "label": "覆盖"}]},
                {"type": "stats", "slot": "cell", "stats": [{"value": "5", "label": "团队"}]},
                {"type": "stats", "slot": "cell", "stats": [{"value": "3", "label": "周期"}]}
            ]
        });
        assert!(problems(&page).is_empty(), "{:?}", problems(&page));
    }

    #[test]
    fn preset_layouts_reject_duplicate_element_types() {
        // `frames/preset.typ` projects the first element of each type; a second
        // one would be dropped silently, so the contract rejects it.
        let page = json!({
            "layout": "feature_grid",
            "title": "两张卡片",
            "elements": [
                {"type": "cards", "variant": "grid", "cards": [{"title": "一"}]},
                {"type": "cards", "variant": "grid", "cards": [{"title": "二"}]}
            ]
        });
        assert!(
            problems(&page).iter().any(|error| error.contains("重复")),
            "{:?}",
            problems(&page)
        );
    }

    #[test]
    fn preset_layouts_reject_elements_the_layout_does_not_read() {
        // `feature_grid` only reads `cards`; a timeline would be projected into
        // a flat field nobody consumes and vanish. The map must reject it.
        let page = json!({
            "layout": "feature_grid",
            "title": "混进来的时间线",
            "elements": [
                {"type": "timeline", "slot": "main", "events": [{"title": "一"}]}
            ]
        });
        assert!(
            problems(&page)
                .iter()
                .any(|error| error.contains("不读取此元素")),
            "{:?}",
            problems(&page)
        );
    }

    #[test]
    fn preset_layouts_pin_slots_and_variants() {
        let wrong_slot = json!({
            "layout": "feature_grid",
            "title": "卡片跑到侧栏",
            "elements": [{"type": "cards", "slot": "side", "variant": "grid", "cards": []}]
        });
        assert!(
            problems(&wrong_slot)
                .iter()
                .any(|error| error.contains("应放在 main")),
            "{:?}",
            problems(&wrong_slot)
        );

        let wrong_variant = json!({
            "layout": "feature_grid",
            "title": "变体不对",
            "elements": [{"type": "cards", "slot": "main", "variant": "outcome", "cards": []}]
        });
        assert!(
            problems(&wrong_variant)
                .iter()
                .any(|error| error.contains("variant 应为 grid")),
            "{:?}",
            problems(&wrong_variant)
        );
    }

    #[test]
    fn preset_element_map_covers_every_preset_and_no_generic_frame() {
        for layout in PRESET_LAYOUTS {
            let specs = crate::layout_map::preset_elements(layout);
            if matches!(*layout, "cover" | "closing") {
                assert!(specs.is_empty(), "{layout}");
            } else {
                assert!(!specs.is_empty(), "{layout}");
            }
        }
        for frame in ["full", "split", "stack", "grid"] {
            assert!(
                crate::layout_map::preset_elements(frame).is_empty(),
                "{frame} is a generic frame, not a preset"
            );
        }
    }

    #[test]
    fn frame_chips_distribute_elements_across_slots() {
        assert_eq!(layout_slots("split", 3), vec!["main", "side", "main"]);
        assert_eq!(layout_slots("stack", 3), vec!["main", "bottom", "top"]);
        assert_eq!(layout_slots("grid", 2), vec!["cell", "cell"]);
        assert_eq!(layout_slots("full", 2), vec!["main", "main"]);

        let one = vec![json!({"type": "list", "slot": "main", "items": []})];
        assert_eq!(slot_for_new_element("split", &one), "side");
        assert_eq!(slot_for_new_element("stack", &one), "bottom");
        assert_eq!(slot_for_new_element("grid", &one), "cell");
        assert_eq!(slot_for_new_element("full", &one), "main");
    }

    #[test]
    fn default_elements_carry_the_requested_slot() {
        let element = default_element("list", "side");
        assert_eq!(element["type"], json!("list"));
        assert_eq!(element["slot"], json!("side"));
        assert!(problems(&json!({"layout": "split", "title": "x", "elements": [element]}))
            .is_empty());
    }

    #[test]
    fn editor_deck_keeps_generic_pages_and_projects_presets() {
        let deck = Value::Array(fixture());
        let editor = editor_deck(&deck);
        let pages = editor.as_array().unwrap();
        // Preset pages come back as their legacy kind for the per-kind forms.
        assert!(pages.iter().any(|p| p.get("kind").is_some()));
        // A generic combination page stays v2.
        let combo = json!({
            "schema": 2,
            "layout": "split",
            "title": "组合",
            "elements": [{"type": "list", "slot": "side", "variant": "bullets", "items": []}]
        });
        let mixed = Value::Array(vec![combo.clone()]);
        let kept = editor_deck(&mixed);
        assert_eq!(kept[0], combo);
    }

    #[test]
    fn unknown_kind_degrades_without_losing_prose() {
        let slide = json!({
            "kind": "infographic",
            "title": "旧信息图",
            "points": [{"title": "一", "body": "第一点"}]
        });
        let v2 = migrate(&slide);
        assert_eq!(v2["layout"], json!("full"));
        assert_eq!(v2["elements"][0]["type"], json!("list"));
        assert_eq!(v2["elements"][0]["items"][0]["title"], json!("一"));
        // The legacy kind is not recoverable for an unknown kind; the body is.
        assert_eq!(to_legacy(&v2)["kind"], json!("section_list"));
    }
}
