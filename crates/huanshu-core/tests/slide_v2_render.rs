//! The v2 wire format must render exactly like the legacy deck it came from.
//!
//! The preset frame reconstructs each layout's flat fields from `elements[]`;
//! this test is the guard that the reconstruction is lossless at the pixel
//! level, not just in JSON.

use serde_json::Value;
use slide_typst::{ExportOptions, Renderer};

#[test]
fn migrated_deck_renders_pixel_identically() {
    let root = env!("CARGO_MANIFEST_DIR");
    let fixture = std::fs::read_to_string(format!(
        "{root}/../../fixtures/all-layout-blueprints.json"
    ))
    .expect("read fixture");
    let legacy: Vec<Value> = serde_json::from_str(&fixture).expect("legacy fixture");
    let migrated = huanshu_core::slide_v2::migrate_deck(&Value::Array(legacy.clone()));
    let migrated: Vec<Value> = migrated.as_array().cloned().unwrap_or_default();
    assert_eq!(migrated.len(), legacy.len());

    let renderer = Renderer::with_system_fonts();
    let options = ExportOptions::default();
    let before = renderer
        .render_png(&legacy, &options, 640, None)
        .expect("render legacy deck");
    let after = renderer
        .render_png(&migrated, &options, 640, None)
        .expect("render v2 deck");

    assert_eq!(
        before.pages.len(),
        after.pages.len(),
        "page count changed after migration"
    );
    assert!(
        before.overflows.is_empty() && after.overflows.is_empty(),
        "fixture overflowed: legacy {:?}, v2 {:?}",
        before.overflows,
        after.overflows
    );
    for (old, new) in before.pages.iter().zip(after.pages.iter()) {
        assert_eq!(old.width, new.width);
        assert_eq!(old.height, new.height);
        if old.png != new.png {
            panic!(
                "page {} (legacy kind {:?}) changed after migration: {} vs {} bytes",
                old.index,
                legacy[old.index]["kind"],
                old.png.len(),
                new.png.len()
            );
        }
    }
}
