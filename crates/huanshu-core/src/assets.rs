//! Image references available to the generator and the editor.
//!
//! Two sources feed one catalogue: image files bundled in the project directory
//! (`figure/`, `public/`) and the project's media library, whose files live under the app
//! data directory and are referenced as `media:<id>`.
//!
//! Since 2026-11 the catalogue is only a **valid-reference set**: images are placed on pages
//! explicitly in the editor, never selected by the generator. That is why every media-library
//! image is included — the old prompt cap of 24 would make the 25th image fail validation.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::db::MediaAsset;

/// Everything the pipeline and the editor may legally reference as an image.
#[derive(Debug, Clone, Default)]
pub struct AssetCatalog {
    refs: HashSet<String>,
}

impl AssetCatalog {
    /// Project-bundled files plus the project's media-library images.
    ///
    /// Never fails: a missing project directory or an empty library simply yields fewer
    /// entries, which is the normal state of a deck that uses no images.
    pub fn collect(project_dir: &Path, media_assets: &[MediaAsset]) -> Self {
        let mut refs = collect_assets(project_dir);
        for asset in media_assets
            .iter()
            .filter(|asset| asset.media_type == "image")
        {
            refs.insert(format!("media:{}", asset.id));
        }
        Self { refs }
    }

    /// References a blueprint may legally contain.
    pub fn refs(&self) -> &HashSet<String> {
        &self.refs
    }

    pub fn contains(&self, reference: &str) -> bool {
        self.refs.contains(reference)
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }
}

/// References for every image file bundled in the project directory: `figure/…`,
/// `/figure/…`, and a bare relative path for files under `figure/`.
pub fn collect_assets(project_root: &Path) -> HashSet<String> {
    project_file_refs(project_root)
        .into_iter()
        .map(|(reference, _)| reference)
        .collect()
}

/// Every reference spelling of the files under `figure/` and `public/`, paired with the
/// file it points to. Single source for the validation set above and for resolving
/// references to bytes (PDF export), so both always agree on what a reference means.
pub fn project_file_refs(project_root: &Path) -> Vec<(String, PathBuf)> {
    let mut refs = Vec::new();
    for base in ["figure", "public"] {
        let root = project_root.join(base);
        collect_dir(&root, &root, &mut refs);
    }
    refs
}

fn collect_dir(root: &Path, current: &Path, refs: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_dir(root, &path, refs);
            continue;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            let prefix = root.file_name().unwrap_or_default().to_string_lossy();
            refs.push((format!("{prefix}/{rel}"), path.clone()));
            refs.push((format!("/{prefix}/{rel}"), path.clone()));
            if prefix == "figure" {
                refs.push((rel.clone(), path.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media_image(id: i64) -> MediaAsset {
        MediaAsset {
            id,
            project_id: 1,
            slide_index: None,
            filename: format!("{id}.png"),
            original_name: format!("架构图{id}.png"),
            media_type: "image".to_string(),
            mime_type: Some("image/png".to_string()),
            storage_path: format!("projects/1/images/{id}.png"),
            caption: None,
            description: None,
            file_size: None,
            width: Some(1920),
            height: Some(1080),
            created_at: 0,
        }
    }

    #[test]
    fn every_media_library_image_is_a_legal_reference() {
        let assets: Vec<MediaAsset> = (1..=30).map(media_image).collect();
        let catalog = AssetCatalog::collect(Path::new("no-such-project-dir"), &assets);
        assert!(catalog.contains("media:1"));
        // The old prompt cap stopped at 24; the 25th image must still be valid.
        assert!(catalog.contains("media:25"));
        assert!(catalog.contains("media:30"));
    }

    #[test]
    fn videos_are_not_offered() {
        let mut video = media_image(9);
        video.media_type = "video".to_string();
        let catalog = AssetCatalog::collect(Path::new("no-such-project-dir"), &[video]);
        assert!(catalog.is_empty());
    }

    #[test]
    fn bundled_files_keep_all_reference_spellings() {
        let root = std::env::temp_dir().join(format!("huanshu-assets-{}", std::process::id()));
        let figure = root.join("figure");
        std::fs::create_dir_all(&figure).expect("create temp figure dir");
        std::fs::write(figure.join("flow.png"), b"stub").expect("write stub asset");

        let catalog = AssetCatalog::collect(&root, &[]);
        assert!(catalog.contains("figure/flow.png"));
        assert!(catalog.contains("/figure/flow.png"));
        assert!(catalog.contains("flow.png"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
