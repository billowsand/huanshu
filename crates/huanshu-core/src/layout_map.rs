//! Layout ↔ element map (single source of truth for preset compositions).
//!
//! The 22 preset layouts are not free-form frames: each one reads a fixed set of
//! elements out of `elements[]` (see `typst/frames/preset.typ`). Before this
//! table existed the relationship lived in two places — the `migrate` match in
//! `slide_v2.rs` and the `preset_fields` inverse — and the contract in
//! [`crate::slide_v2::problems`] never checked it, so an element the preset does
//! not read (say a `timeline` dropped into `feature_grid`) passed validation and
//! silently disappeared.
//!
//! The table below is the wire contract:
//!
//! * `migrate` builds a preset page from these specs;
//! * `problems` rejects elements the preset does not read, and elements in the
//!   wrong slot;
//! * the Typst adapter (`frames/preset.typ`) is tested against the same list.
//!
//! Keep it in sync with `PRESET_LAYOUTS` and `preset_fields`. Generic frames
//! (`full` / `split` / `stack` / `grid`) do **not** appear here.

/// One element a preset layout consumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetElement {
    /// Slot the element must occupy (`main` / `side`).
    pub slot: &'static str,
    /// Element `type` (`cards`, `list`, …).
    pub kind: &'static str,
    /// Variant the layout renders (`Some("agenda")` for overview). Presets
    /// force the variant in Typst, so the element payload must carry it too or
    /// `slide_v2::to_legacy` (which looks elements up by variant) loses it.
    pub variant: Option<&'static str>,
    /// Legacy flat field the element is projected from, used by `migrate`.
    pub source: &'static str,
    /// `true`: always emitted (even when empty). `false`: only when `source`
    /// has data — the media layout adds its side list only when there are
    /// points.
    pub required: bool,
}

const COVER: &[PresetElement] = &[];
const CLOSING: &[PresetElement] = &[];
const OVERVIEW: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("agenda"),
    source: "overview_items",
    required: true,
}];
const SECTION_INTRO: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("agenda"),
    source: "cards",
    required: true,
}];
const FEATURE_GRID: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("grid"),
    source: "cards",
    required: true,
}];
const OUTCOME_GRID: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("outcome"),
    source: "cards",
    required: true,
}];
const ISSUE_STACK: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("stack"),
    source: "cards",
    required: true,
}];
const SECTION_LIST: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "list",
    variant: Some("numbered"),
    source: "list_items",
    required: true,
}];
const CENTER_GRID: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "cards",
    variant: Some("icon"),
    source: "center_items",
    required: true,
}];
const TIMELINE: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "timeline",
    variant: None,
    source: "timeline_events",
    required: true,
}];
const STEP_FLOW: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "steps",
    variant: None,
    source: "steps",
    required: true,
}];
const PROCESS: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "phases",
    variant: None,
    source: "phases",
    required: true,
}];
const COMPARE: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "compare",
    variant: None,
    source: "compare_data",
    required: true,
}];
const SWOT: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "swot",
    variant: None,
    source: "swot_data",
    required: true,
}];
const STAT_BOARD: &[PresetElement] = &[PresetElement {
    slot: "main",
    kind: "stats",
    variant: None,
    source: "stats",
    required: true,
}];
const CHART_FOCUS: &[PresetElement] = &[
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("bullets"),
        source: "points",
        required: true,
    },
    PresetElement {
        slot: "main",
        kind: "chart",
        variant: None,
        source: "chart",
        required: true,
    },
];
const TABLE_FOCUS: &[PresetElement] = &[
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("bullets"),
        source: "points",
        required: true,
    },
    PresetElement {
        slot: "main",
        kind: "table",
        variant: None,
        source: "table",
        required: true,
    },
];
const QUOTE_FOCUS: &[PresetElement] = &[
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("bullets"),
        source: "points",
        required: false,
    },
    PresetElement {
        slot: "main",
        kind: "quote",
        variant: None,
        source: "quote",
        required: true,
    },
];
const FOCUS_EXAMPLE: &[PresetElement] = &[
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("bullets"),
        source: "points",
        required: true,
    },
    PresetElement {
        slot: "main",
        kind: "example",
        variant: None,
        source: "ranking",
        required: true,
    },
];
const SPLIT_LAYERS: &[PresetElement] = &[
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("numbered"),
        source: "left_items",
        required: true,
    },
    PresetElement {
        slot: "main",
        kind: "layers",
        variant: None,
        source: "layers",
        required: true,
    },
];
const SPOTLIGHT: &[PresetElement] = &[
    PresetElement {
        slot: "main",
        kind: "media",
        variant: None,
        source: "images",
        required: true,
    },
    PresetElement {
        slot: "side",
        kind: "panels",
        variant: None,
        source: "panels",
        required: true,
    },
];
const MEDIA: &[PresetElement] = &[
    PresetElement {
        slot: "main",
        kind: "media",
        variant: None,
        source: "media_items",
        required: true,
    },
    PresetElement {
        slot: "side",
        kind: "list",
        variant: Some("bullets"),
        source: "points",
        required: false,
    },
];

/// Every preset layout id, in the same order as `slide_v2::PRESET_LAYOUTS`.
pub const PRESET_LAYOUTS: &[&str] = &[
    "cover",
    "closing",
    "overview",
    "section_intro",
    "feature_grid",
    "outcome_grid",
    "issue_stack",
    "section_list",
    "center_grid",
    "timeline",
    "step_flow",
    "process",
    "compare",
    "swot",
    "stat_board",
    "chart_focus",
    "table_focus",
    "quote_focus",
    "focus_example",
    "split_layers",
    "spotlight",
    "media",
];

/// The elements a preset layout reads. Empty for generic frames and for
/// `cover` / `closing`, which carry no elements.
pub fn preset_elements(layout: &str) -> &'static [PresetElement] {
    match layout {
        "cover" => COVER,
        "closing" => CLOSING,
        "overview" => OVERVIEW,
        "section_intro" => SECTION_INTRO,
        "feature_grid" => FEATURE_GRID,
        "outcome_grid" => OUTCOME_GRID,
        "issue_stack" => ISSUE_STACK,
        "section_list" => SECTION_LIST,
        "center_grid" => CENTER_GRID,
        "timeline" => TIMELINE,
        "step_flow" => STEP_FLOW,
        "process" => PROCESS,
        "compare" => COMPARE,
        "swot" => SWOT,
        "stat_board" => STAT_BOARD,
        "chart_focus" => CHART_FOCUS,
        "table_focus" => TABLE_FOCUS,
        "quote_focus" => QUOTE_FOCUS,
        "focus_example" => FOCUS_EXAMPLE,
        "split_layers" => SPLIT_LAYERS,
        "spotlight" => SPOTLIGHT,
        "media" => MEDIA,
        _ => &[],
    }
}

/// Whether `kind` may occupy `slot` in a preset layout. Generic frames are not
/// covered here (they accept every element); this is the preset contract.
pub fn preset_accepts(layout: &str, slot: &str, kind: &str) -> bool {
    preset_elements(layout)
        .iter()
        .any(|spec| spec.slot == slot && spec.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_layout_has_a_spec_and_the_ids_match() {
        assert_eq!(PRESET_LAYOUTS.len(), 22);
        for layout in PRESET_LAYOUTS {
            let specs = preset_elements(layout);
            if matches!(*layout, "cover" | "closing") {
                assert!(specs.is_empty(), "{layout} should carry no elements");
            } else {
                assert!(
                    !specs.is_empty(),
                    "{layout} must map to at least one element"
                );
            }
        }
        assert!(
            preset_elements("full").is_empty(),
            "generic frames are not presets"
        );
    }

    #[test]
    fn preset_specs_use_known_slots_and_element_types() {
        const SLOTS: &[&str] = &["main", "side"];
        const KINDS: &[&str] = &[
            "stats", "chart", "media", "cards", "list", "timeline", "steps", "phases", "compare",
            "swot", "layers", "panels", "example", "table", "quote",
        ];
        for layout in PRESET_LAYOUTS {
            for spec in preset_elements(layout) {
                assert!(SLOTS.contains(&spec.slot), "{layout}: {}", spec.slot);
                assert!(KINDS.contains(&spec.kind), "{layout}: {}", spec.kind);
            }
        }
    }
}
