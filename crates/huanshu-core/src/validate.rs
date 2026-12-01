use crate::icon::IconIndex;
use crate::types::{AspectRatio, SlideBlueprint, SlideKind};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ValidationIssue {
    /// Index of the offending slide within the validated slice.
    pub slide_index: usize,
    pub message: String,
}

pub fn validate_blueprints(
    blueprints: &[SlideBlueprint],
    icon_index: &IconIndex,
    asset_paths: &HashSet<String>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let schema = crate::editor_schema::editor_schema();
    for (idx, slide) in blueprints.iter().enumerate() {
        if let Ok(value) = slide.contract_value() {
            for message in crate::slide_contract::errors(&schema, &value, true) {
                issues.push(issue(idx, message));
            }
        }

        // Scale card/item count limits by aspect ratio so wide-format slides can
        // hold more columns (8 for 32:9, 12 for 48:9) without failing validation.
        let cols_multiplier: usize = match slide.aspect_ratio {
            Some(AspectRatio::Ratio32x9) => 2,
            Some(AspectRatio::Ratio48x9) => 3,
            _ => 1,
        };

        if slide.title.trim().is_empty() {
            issues.push(issue(idx, "title is empty"));
        }
        if slide.kind == SlideKind::Spotlight && slide.panels.is_empty() {
            issues.push(issue(idx, "spotlight slide requires at least one panel"));
        }
        if slide.kind == SlideKind::Overview && slide.overview_items.is_empty() {
            issues.push(issue(idx, "overview slide requires overview_items"));
        }
        if slide.kind == SlideKind::SectionIntro && slide.cards.is_empty() {
            issues.push(issue(idx, "section intro requires cards"));
        }
        if slide.kind == SlideKind::FeatureGrid && slide.cards.is_empty() {
            issues.push(issue(idx, "feature grid requires cards"));
        }
        if slide.kind == SlideKind::IssueStack && slide.cards.is_empty() {
            issues.push(issue(idx, "issue stack requires cards"));
        }
        if slide.kind == SlideKind::SectionIntro {
            for (card_idx, card) in slide.cards.iter().enumerate() {
                let has_content = card.body.as_ref().is_some_and(|v| !v.trim().is_empty())
                    || !card.items.is_empty()
                    || card
                        .conclusion
                        .as_ref()
                        .is_some_and(|v| !v.trim().is_empty());
                if !has_content {
                    issues.push(issue(
                        idx,
                        format!(
                            "section intro card {} has no body/items/conclusion",
                            card_idx + 1
                        ),
                    ));
                }
            }
        }
        if slide.kind == SlideKind::FeatureGrid {
            for (card_idx, card) in slide.cards.iter().enumerate() {
                let has_content = card.body.as_ref().is_some_and(|v| !v.trim().is_empty())
                    || !card.items.is_empty()
                    || card
                        .conclusion
                        .as_ref()
                        .is_some_and(|v| !v.trim().is_empty());
                if !has_content {
                    issues.push(issue(
                        idx,
                        format!(
                            "feature grid card {} has no body/items/conclusion",
                            card_idx + 1
                        ),
                    ));
                }
            }
        }
        for icon in slide.iter_icons() {
            if !icon_index.contains(icon) {
                issues.push(issue(idx, format!("invalid icon: {icon}")));
            }
        }
        for image in slide.iter_images() {
            if !asset_exists(image, asset_paths) {
                issues.push(issue(idx, format!("missing image asset: {image}")));
            }
        }
        if slide.kind == SlideKind::SplitLayers && slide.layers.is_empty() {
            issues.push(issue(idx, "split layers slide requires at least one layer"));
        }
        if slide.kind == SlideKind::SplitLayers && slide.left_items.is_empty() {
            issues.push(issue(idx, "split layers slide requires left_items"));
        }
        if slide.kind == SlideKind::FocusExample && slide.points.is_empty() {
            issues.push(issue(
                idx,
                "focus example slide requires at least one point",
            ));
        }
        if slide.kind == SlideKind::StatBoard {
            if slide.stats.len() < 2 {
                issues.push(issue(idx, "stat board requires at least two stats"));
            }
            for (stat_idx, stat) in slide.stats.iter().enumerate() {
                if stat.value.trim().is_empty() {
                    issues.push(issue(
                        idx,
                        format!("stat board tile {} requires a value", stat_idx + 1),
                    ));
                }
                if stat.label.trim().is_empty() {
                    issues.push(issue(
                        idx,
                        format!("stat board tile {} requires a label", stat_idx + 1),
                    ));
                }
            }
        }
        if slide.kind == SlideKind::OutcomeGrid && slide.cards.is_empty() {
            issues.push(issue(idx, "outcome grid requires cards"));
        }
        if slide.kind == SlideKind::OutcomeGrid {
            for (card_idx, card) in slide.cards.iter().enumerate() {
                if !has_text(card.body.as_deref()) {
                    issues.push(issue(
                        idx,
                        format!("outcome grid card {} requires body", card_idx + 1),
                    ));
                }
            }
        }
        if slide.kind == SlideKind::SectionList && slide.list_items.is_empty() {
            issues.push(issue(idx, "section list requires list_items"));
        }
        if slide.kind == SlideKind::FeatureGrid && slide.cards.len() > 4 * cols_multiplier {
            issues.push(issue(
                idx,
                format!(
                    "feature grid supports at most {} cards for this aspect ratio",
                    4 * cols_multiplier
                ),
            ));
        }
        if slide.kind == SlideKind::IssueStack && slide.cards.len() > 4 * cols_multiplier {
            issues.push(issue(
                idx,
                format!(
                    "issue stack supports at most {} cards for this aspect ratio",
                    4 * cols_multiplier
                ),
            ));
        }
        let section_intro_limit = if cols_multiplier == 1 {
            6
        } else {
            4 * cols_multiplier
        };
        if slide.kind == SlideKind::SectionIntro && slide.cards.len() > section_intro_limit {
            issues.push(issue(
                idx,
                format!(
                    "section intro supports at most {} cards for this aspect ratio",
                    section_intro_limit
                ),
            ));
        }
        if slide.kind == SlideKind::SectionList && slide.list_items.len() > 4 * cols_multiplier {
            issues.push(issue(
                idx,
                format!(
                    "section list supports at most {} items for this aspect ratio",
                    4 * cols_multiplier
                ),
            ));
        }
        if slide.kind == SlideKind::CenterGrid && slide.center_items.len() > 4 * cols_multiplier {
            issues.push(issue(
                idx,
                format!(
                    "center grid supports at most {} items for this aspect ratio",
                    4 * cols_multiplier
                ),
            ));
        }
        if slide.kind == SlideKind::CenterGrid && slide.center_items.is_empty() {
            issues.push(issue(idx, "center grid requires center_items"));
        }
        if slide.kind == SlideKind::Timeline && slide.timeline_events.is_empty() {
            issues.push(issue(idx, "timeline slide requires timeline_events"));
        }
        if slide.kind == SlideKind::StepFlow && slide.steps.len() < 2 {
            issues.push(issue(idx, "step flow requires at least 2 steps"));
        }
        if slide.kind == SlideKind::StepFlow && slide.steps.len() > 5 + 2 * (cols_multiplier - 1) {
            issues.push(issue(
                idx,
                format!(
                    "step flow supports at most {} steps for this aspect ratio",
                    5 + 2 * (cols_multiplier - 1)
                ),
            ));
        }
        if slide.kind == SlideKind::Process && slide.phases.is_empty() {
            issues.push(issue(idx, "process slide requires phases"));
        }
        if slide.kind == SlideKind::Process && slide.phases.len() > 4 + 2 * (cols_multiplier - 1) {
            issues.push(issue(
                idx,
                format!(
                    "process slide supports at most {} phases for this aspect ratio",
                    4 + 2 * (cols_multiplier - 1)
                ),
            ));
        }
        if slide.kind == SlideKind::Process {
            for (phase_idx, phase) in slide.phases.iter().enumerate() {
                if phase.steps.is_empty() {
                    issues.push(issue(
                        idx,
                        format!("process phase {} requires steps", phase_idx + 1),
                    ));
                }
            }
        }
        if slide.kind == SlideKind::Spotlight && slide.panels.len() > 3 {
            issues.push(issue(idx, "spotlight slide supports at most 3 panels"));
        }
        if slide.kind == SlideKind::Timeline
            && !slide.timeline_events.is_empty()
            && slide.timeline_events.len() < 3
        {
            issues.push(issue(idx, "timeline slide requires at least 3 events"));
        }
        if slide.kind == SlideKind::Compare {
            let Some(compare) = slide.compare_data.as_ref() else {
                issues.push(issue(idx, "compare slide requires compare_data"));
                continue;
            };
            if compare.left.items.is_empty() {
                issues.push(issue(idx, "compare slide left side requires items"));
            }
            if compare.right.items.is_empty() {
                issues.push(issue(idx, "compare slide right side requires items"));
            }
            if compare.left.items.len() < 2 {
                issues.push(issue(
                    idx,
                    "compare slide left side should have at least 2 items",
                ));
            }
            if compare.right.items.len() < 2 {
                issues.push(issue(
                    idx,
                    "compare slide right side should have at least 2 items",
                ));
            }
        }
        if slide.kind == SlideKind::ChartFocus {
            validate_chart(idx, slide, &mut issues);
        }
        if slide.kind == SlideKind::TableFocus {
            validate_table(idx, slide, &mut issues);
        }
        if slide.kind == SlideKind::QuoteFocus {
            validate_quote(idx, slide, &mut issues);
        }
        if slide.kind == SlideKind::Swot {
            let Some(swot) = slide.swot_data.as_ref() else {
                issues.push(issue(idx, "swot slide requires swot_data"));
                continue;
            };
            if swot.quadrants.len() != 4 {
                issues.push(issue(idx, "swot slide requires exactly 4 quadrants"));
            }
            const VALID_SWOT_KEYS: &[&str] =
                &["strengths", "weaknesses", "opportunities", "threats"];
            for (quad_idx, quadrant) in swot.quadrants.iter().enumerate() {
                if quadrant.items.is_empty() {
                    issues.push(issue(
                        idx,
                        format!("swot quadrant {} requires at least one item", quad_idx + 1),
                    ));
                }
                if !VALID_SWOT_KEYS.contains(&quadrant.key.as_str()) {
                    issues.push(issue(
                        idx,
                        format!(
                            "swot quadrant {} has invalid key '{}'; must be one of strengths, weaknesses, opportunities, threats",
                            quad_idx + 1,
                            quadrant.key
                        ),
                    ));
                }
            }
        }
        // Validate tone values across all tone-bearing fields
        for (field, tone) in collect_tones(slide) {
            if !crate::editor_schema::TONE_OPTIONS.contains(&tone.as_str()) {
                issues.push(issue(
                    idx,
                    format!("invalid tone '{tone}' in {field}; must be a supported tone"),
                ));
            }
        }
    }
    issues
}

fn validate_chart(idx: usize, slide: &SlideBlueprint, issues: &mut Vec<ValidationIssue>) {
    let Some(chart) = slide.chart.as_ref() else {
        issues.push(issue(idx, "chart focus slide requires chart"));
        return;
    };
    for problem in chart.problems() {
        issues.push(issue(idx, problem));
    }
}

fn validate_table(idx: usize, slide: &SlideBlueprint, issues: &mut Vec<ValidationIssue>) {
    let Some(table) = slide.table.as_ref() else {
        issues.push(issue(idx, "table focus slide requires table"));
        return;
    };
    for problem in table.problems() {
        issues.push(issue(idx, problem));
    }
}

fn validate_quote(idx: usize, slide: &SlideBlueprint, issues: &mut Vec<ValidationIssue>) {
    let Some(quote) = slide.quote.as_ref() else {
        issues.push(issue(idx, "quote focus slide requires quote"));
        return;
    };
    for problem in quote.problems() {
        issues.push(issue(idx, problem));
    }
}

fn asset_exists(image: &str, paths: &HashSet<String>) -> bool {
    if paths.contains(image) {
        return true;
    }

    if parse_media_ref(image).is_some() {
        return true;
    }

    let path = Path::new(image);
    path.is_absolute() && path.exists()
}

fn parse_media_ref(value: &str) -> Option<i64> {
    value.strip_prefix("media:")?.parse::<i64>().ok()
}

fn issue(slide_idx: usize, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue {
        slide_index: slide_idx,
        message: format!("slide {}: {}", slide_idx + 1, message.into()),
    }
}

fn has_text(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.trim().is_empty())
}

/// Collect all (field_description, tone_value) pairs from a slide for tone validation.
fn collect_tones(slide: &SlideBlueprint) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, c) in slide.cards.iter().enumerate() {
        if let Some(t) = &c.tone {
            out.push((format!("card[{}].tone", i), t.clone()));
        }
    }
    for (i, p) in slide.panels.iter().enumerate() {
        if let Some(t) = &p.tone {
            out.push((format!("panel[{}].tone", i), t.clone()));
        }
    }
    for (i, l) in slide.layers.iter().enumerate() {
        if let Some(t) = &l.tone {
            out.push((format!("layer[{}].tone", i), t.clone()));
        }
    }
    for (i, ci) in slide.center_items.iter().enumerate() {
        if let Some(t) = &ci.tone {
            out.push((format!("center_item[{}].tone", i), t.clone()));
        }
    }
    for (i, s) in slide.steps.iter().enumerate() {
        if let Some(t) = &s.tone {
            out.push((format!("step[{}].tone", i), t.clone()));
        }
    }
    for (i, ph) in slide.phases.iter().enumerate() {
        if let Some(t) = &ph.tone {
            out.push((format!("phase[{}].tone", i), t.clone()));
        }
    }
    for (i, ev) in slide.timeline_events.iter().enumerate() {
        if let Some(t) = &ev.tone {
            out.push((format!("timeline_event[{}].tone", i), t.clone()));
        }
    }
    if let Some(cd) = &slide.compare_data {
        if let Some(t) = &cd.left.tone {
            out.push(("compare_data.left.tone".into(), t.clone()));
        }
        if let Some(t) = &cd.right.tone {
            out.push(("compare_data.right.tone".into(), t.clone()));
        }
    }
    if let Some(sd) = &slide.swot_data {
        for (i, q) in sd.quadrants.iter().enumerate() {
            if let Some(t) = &q.tone {
                out.push((format!("swot.quadrant[{}].tone", i), t.clone()));
            }
        }
    }
    out
}

#[allow(dead_code)]
pub fn deck_output_path(project_root: &Path, output: &Path) -> PathBuf {
    if output.is_absolute() {
        output.to_path_buf()
    } else {
        project_root.join(output)
    }
}
