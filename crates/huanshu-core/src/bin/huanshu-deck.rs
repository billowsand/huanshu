use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{bail, Context, Result};
use huanshu_core::services::{export, projects, storage};
use huanshu_core::state::storage_paths;
use huanshu_core::types::SlideBlueprint;
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ASPECTS: [&str; 3] = ["ratio_16x9", "ratio_32x9", "ratio_48x9"];
const THEMES: [&str; 6] = [
    "light-notes",
    "light-terminal",
    "light-editorial",
    "dark-terminal",
    "dark-yellow",
    "dark-blue",
];

struct Config {
    workdir: PathBuf,
    project_name: String,
    aspect: String,
    theme: String,
}

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(workdir: &Path) -> Result<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let root = workdir.join(format!(
            ".huanshu-deck-sandbox-{}-{nonce}",
            std::process::id()
        ));
        if root.exists() {
            bail!("refusing to reuse sandbox: {}", root.display());
        }
        let paths = storage_paths(Some(&root));
        fs::create_dir_all(&paths.data_dir)?;
        Ok(Self { root })
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn usage() {
    println!(
        "huanshu-deck {VERSION}\n\
         Build and validate a portable Huanshu deck without Rust or Python at runtime.\n\n\
         USAGE:\n  huanshu-deck <workdir> <project-name> [--aspect <ratio>] [--theme <theme>]\n\n\
         INPUTS IN WORKDIR:\n  source.md  blueprints.json  media.json  assets/<files>\n\n\
         OPTIONS:\n  --aspect  ratio_16x9 (default), ratio_32x9, ratio_48x9\n  \
         --theme   light-editorial (default), light-notes, light-terminal,\n            \
         dark-terminal, dark-yellow, dark-blue\n  --help    Show this help\n  --version Show version"
    );
}

fn parse_config() -> Result<Config> {
    let mut args = std::env::args().skip(1);
    let workdir = args.next().context("missing <workdir>")?;
    let project_name = args.next().context("missing <project-name>")?;
    let mut aspect = "ratio_16x9".to_string();
    let mut theme = "light-editorial".to_string();
    while let Some(arg) = args.next() {
        let value = args
            .next()
            .with_context(|| format!("missing value for {arg}"))?;
        match arg.as_str() {
            "--aspect" => aspect = value,
            "--theme" => theme = value,
            _ => bail!("unknown option: {arg}"),
        }
    }
    if project_name.trim().is_empty() {
        bail!("project name cannot be empty");
    }
    if !ASPECTS.contains(&aspect.as_str()) {
        bail!("unsupported aspect ratio: {aspect}");
    }
    if !THEMES.contains(&theme.as_str()) {
        bail!("unsupported theme: {theme}");
    }
    Ok(Config {
        workdir: PathBuf::from(workdir),
        project_name: project_name.trim().to_string(),
        aspect,
        theme,
    })
}

fn safe_name(name: &str) -> String {
    let mut result: String = name
        .chars()
        .map(|ch| if "\\/:*?\"<>|".contains(ch) { '-' } else { ch })
        .collect();
    result = result.trim_matches([' ', '.']).to_string();
    if result.is_empty() {
        result = "huanshu-deck".to_string();
    }
    let upper = result.to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"]
        .into_iter()
        .chain((1..=9).map(|n| match n {
            1 => "COM1",
            2 => "COM2",
            3 => "COM3",
            4 => "COM4",
            5 => "COM5",
            6 => "COM6",
            7 => "COM7",
            8 => "COM8",
            _ => "COM9",
        }))
        .chain((1..=9).map(|n| match n {
            1 => "LPT1",
            2 => "LPT2",
            3 => "LPT3",
            4 => "LPT4",
            5 => "LPT5",
            6 => "LPT6",
            7 => "LPT7",
            8 => "LPT8",
            _ => "LPT9",
        }))
        .any(|reserved| upper == reserved);
    if reserved {
        result.insert(0, '_');
    }
    result
}

fn collect_media_refs(value: &Value, refs: &mut HashSet<String>) {
    match value {
        Value::String(text) if text.starts_with("media:") => {
            refs.insert(text.clone());
        }
        Value::Array(items) => {
            for item in items {
                collect_media_refs(item, refs);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                collect_media_refs(item, refs);
            }
        }
        _ => {}
    }
}

fn validate_input(slides: &[Value], media: &[Value], aspect: &str) -> Result<()> {
    if slides.is_empty() {
        bail!("blueprints.json must be a non-empty array");
    }
    if slides[0].get("kind").and_then(Value::as_str) != Some("cover") {
        bail!("first slide must be cover");
    }
    if slides
        .last()
        .and_then(|slide| slide.get("kind"))
        .and_then(Value::as_str)
        != Some("closing")
    {
        bail!("last slide must be closing");
    }
    if slides[0].get("aspect_ratio").and_then(Value::as_str) != Some(aspect) {
        bail!("first slide aspect_ratio must match --aspect");
    }

    let mut ids = HashSet::new();
    let mut filenames = HashSet::new();
    for (index, row) in media.iter().enumerate() {
        let id = row
            .get("id")
            .and_then(Value::as_i64)
            .with_context(|| format!("media[{index}].id must be an integer"))?;
        if id <= 0 || !ids.insert(id) {
            bail!("media ids must be unique positive integers");
        }
        let filename = row
            .get("filename")
            .and_then(Value::as_str)
            .with_context(|| format!("media[{index}].filename must be a string"))?;
        if filename.is_empty()
            || Path::new(filename)
                .file_name()
                .and_then(|name| name.to_str())
                != Some(filename)
            || !filenames.insert(filename.to_string())
        {
            bail!("media filenames must be unique plain filenames");
        }
    }
    let known: HashSet<String> = ids.into_iter().map(|id| format!("media:{id}")).collect();
    let mut refs = HashSet::new();
    for slide in slides {
        collect_media_refs(slide, &mut refs);
    }
    let missing: Vec<_> = refs.difference(&known).collect();
    if !missing.is_empty() {
        bail!("blueprint references missing media rows: {missing:?}");
    }
    Ok(())
}

fn mime_type(row: &Value, filename: &str) -> String {
    if let Some(mime) = row.get("mime_type").and_then(Value::as_str) {
        return mime.to_string();
    }
    match Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn write_package(
    config: &Config,
    markdown: &str,
    blueprint_text: &str,
    media: &[Value],
    package: &Path,
) -> Result<()> {
    let file = fs::File::create(package)
        .with_context(|| format!("create package {}", package.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs() as i64;
    let manifest = json!({
        "version": "1.0",
        "project_name": config.project_name,
        "exported_at": now,
    });
    let project = json!({
        "id": 0,
        "name": config.project_name,
        "md_content": markdown,
        "blueprints_json": blueprint_text,
        "media_root": "",
        "aspect_ratio": config.aspect,
        "created_at": now,
        "updated_at": now,
    });
    for (name, text) in [
        ("manifest.json", serde_json::to_string_pretty(&manifest)?),
        (
            "content/project.json",
            serde_json::to_string_pretty(&project)?,
        ),
        ("content/blueprints.json", blueprint_text.to_string()),
    ] {
        zip.start_file(name, options)?;
        zip.write_all(text.as_bytes())?;
    }

    let mut packed_media = Vec::with_capacity(media.len());
    let mut asset_map = serde_json::Map::new();
    for row in media {
        let id = row["id"].as_i64().unwrap();
        let filename = row["filename"].as_str().unwrap();
        let source = config.workdir.join("assets").join(filename);
        let bytes =
            fs::read(&source).with_context(|| format!("read asset {}", source.display()))?;
        let packed = json!({
            "id": id,
            "slide_index": Value::Null,
            "filename": filename,
            "original_name": row.get("original_name").cloned().unwrap_or(json!(filename)),
            "media_type": "image",
            "mime_type": mime_type(row, filename),
            "storage_path": format!("projects/1/images/{filename}"),
            "caption": row.get("caption").cloned().unwrap_or(Value::Null),
            "description": row.get("description").cloned().unwrap_or(Value::Null),
            "file_size": bytes.len(),
            "width": row.get("width").cloned().unwrap_or(Value::Null),
            "height": row.get("height").cloned().unwrap_or(Value::Null),
        });
        packed_media.push(packed);
        asset_map.insert(
            format!("media:{id}"),
            Value::String(format!("assets/{filename}")),
        );
        zip.start_file(format!("content/media/images/{filename}"), options)?;
        zip.write_all(&bytes)?;
    }
    zip.start_file("content/media.json", options)?;
    zip.write_all(serde_json::to_string_pretty(&packed_media)?.as_bytes())?;
    zip.finish()?;
    fs::write(
        config.workdir.join("assets.json"),
        serde_json::to_string_pretty(&Value::Object(asset_map))? + "\n",
    )?;
    Ok(())
}

fn print_diagnostics(overflows: &[slide_typst::Overflow], missing: &[slide_typst::MissingAsset]) {
    for item in overflows {
        eprintln!("OVERFLOW: {item:?}");
    }
    for item in missing {
        eprintln!("MISSING_ASSET: {item:?}");
    }
}

fn run(config: Config) -> Result<()> {
    if !config.workdir.is_dir() {
        bail!("workdir is not a directory: {}", config.workdir.display());
    }
    let markdown = fs::read_to_string(config.workdir.join("source.md"))?;
    let mut slides: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(config.workdir.join("blueprints.json"))?)?;
    let media: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(config.workdir.join("media.json"))?)?;
    validate_input(&slides, &media, &config.aspect)?;
    let blueprint_text = serde_json::to_string_pretty(&slides)? + "\n";
    fs::write(config.workdir.join("blueprints.json"), &blueprint_text)?;

    let output_name = safe_name(&config.project_name);
    let package = config.workdir.join(format!("{output_name}.keynn"));
    let pdf = config.workdir.join(format!("{output_name}.pdf"));
    let preview = config.workdir.join("preview");
    write_package(&config, &markdown, &blueprint_text, &media, &package)?;
    println!("KEYNN={}", package.display());

    let sandbox = Sandbox::new(&config.workdir)?;
    unsafe { std::env::set_var("HUANSHU_HOME", &sandbox.root) };
    let state = Mutex::new(huanshu_core::AppState::load());
    let bytes = fs::read(&package)?;
    let project_id =
        storage::import_project(&state, bytes, None).map_err(|e| anyhow::anyhow!(e))?;
    let project = projects::get_project(&state, project_id).map_err(|e| anyhow::anyhow!(e))?;
    let typed: Vec<SlideBlueprint> = huanshu_core::slide_v2::parse_deck(&project.blueprints_json)?;
    let (export_slides, options, theme_fallback) =
        export::prepare_export_values(&state, Some(project_id), None, Some(config.theme.clone()))
            .map_err(|e| anyhow::anyhow!(e))?;
    if let Some(fallback) = theme_fallback {
        bail!("theme fallback: {fallback}");
    }
    if typed.len() != export_slides.len() {
        bail!("slide count changed during import");
    }

    let renderer = slide_typst::Renderer::with_system_fonts();
    let rendered = renderer.render_pdf(&export_slides, &options)?;
    fs::write(&pdf, &rendered.pdf)?;
    print_diagnostics(&rendered.overflows, &rendered.missing_assets);
    if rendered.pages != export_slides.len()
        || !rendered.overflows.is_empty()
        || !rendered.missing_assets.is_empty()
    {
        bail!("PDF validation failed");
    }
    println!("PDF={}", pdf.display());

    fs::create_dir_all(&preview)?;
    let pngs = renderer.render_png(&export_slides, &options, 1920, None)?;
    print_diagnostics(&pngs.overflows, &pngs.missing_assets);
    if pngs.pages.len() != export_slides.len()
        || !pngs.overflows.is_empty()
        || !pngs.missing_assets.is_empty()
    {
        bail!("PNG validation failed");
    }
    for page in &pngs.pages {
        let kind = export_slides
            .get(page.index)
            .and_then(|slide| slide.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("slide");
        let path = preview.join(format!("{:02}-{kind}.png", page.index + 1));
        fs::write(path, &page.png)?;
    }
    println!("PREVIEW={}", preview.display());
    println!("SLIDES={}", export_slides.len());
    println!("PAGES={}", rendered.pages);
    println!("OVERFLOWS={}", rendered.overflows.len());
    println!("MISSING_ASSETS={}", rendered.missing_assets.len());
    println!("OK=real import + strict contract + PDF + PNG");
    slides.clear();
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        usage();
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("huanshu-deck {VERSION}");
        return;
    }
    let result = parse_config().and_then(run);
    if let Err(error) = result {
        eprintln!("ERROR: {error:#}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_handles_windows_rules() {
        assert_eq!(safe_name("a/b:c"), "a-b-c");
        assert_eq!(safe_name("CON"), "_CON");
        assert_eq!(safe_name(" .. "), "huanshu-deck");
    }

    #[test]
    fn media_refs_are_found_recursively() {
        let value = json!({"image": "media:2", "images": ["media:1"], "other": 3});
        let mut refs = HashSet::new();
        collect_media_refs(&value, &mut refs);
        assert_eq!(refs, HashSet::from(["media:1".into(), "media:2".into()]));
    }
}
