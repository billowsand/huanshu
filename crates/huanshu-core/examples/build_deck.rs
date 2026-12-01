//! 把一份手写的牌组 JSON 走一遍「入库前校验 → 落库 → 导出」的真实服务路径，
//! 产出可导入幻述的 `.keynn` 包与 PDF。
//!
//! ```text
//! cargo run -p huanshu-core --example build_deck -- <沙箱 home> <deck.json> <assets.json> <输出目录>
//! ```
//!
//! 沙箱 home 必须是 `HUANSHU_HOME` 下的隔离目录（绝不写用户的真实数据目录）。
//! 图片以 `figure/…` 引用写进素材库，牌组里的引用随之改写成 `media:<id>`——
//! 与编辑器插入素材的路径一致，导出与演示都能解析。

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::Value;

use huanshu_core::services::{export, media, projects, storage};
use huanshu_core::state::SharedState;
use huanshu_core::types::AspectRatio;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let home = PathBuf::from(args.next().context("usage: build_deck <home> <deck.json> <assets.json> <out-dir>")?);
    let deck_path = PathBuf::from(args.next().context("deck json")?);
    let assets_path = PathBuf::from(args.next().context("assets json")?);
    let out_dir = PathBuf::from(args.next().context("out dir")?);
    let theme = args.next().unwrap_or_else(|| "light-editorial".to_string());
    let ratio = match args.next().as_deref() {
        Some("ratio_16x9") => AspectRatio::Ratio16x9,
        Some("ratio_48x9") => AspectRatio::Ratio48x9,
        _ => AspectRatio::Ratio32x9,
    };

    std::fs::create_dir_all(&out_dir)?;
    let absolute = std::fs::canonicalize(&out_dir).unwrap_or_else(|_| out_dir.clone());
    let work = std::env::current_dir()?.join("target");
    if !absolute.starts_with(std::fs::canonicalize(&work).unwrap_or(work.clone())) {
        bail!("输出目录必须位于仓库的 target/ 之下：{}", absolute.display());
    }

    // 素材导入要 await，多模态没配时跳过；整个流程跑在一个 tokio 运行时里。
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(run(home, deck_path, assets_path, out_dir, theme, ratio))
}

async fn run(
    home: PathBuf,
    deck_path: PathBuf,
    assets_path: PathBuf,
    out_dir: PathBuf,
    theme: String,
    ratio: AspectRatio,
) -> Result<()> {
    unsafe { std::env::set_var("HUANSHU_HOME", &home) };
    let state: SharedState = std::sync::Mutex::new(huanshu_core::AppState::load());
    // 沙箱直接进项目页：否则首次向导会挡住 `--route project:…`。
    {
        let st = state.lock().unwrap();
        let db = st.db.lock().unwrap();
        huanshu_core::db::mark_first_run_done(&db).context("mark first run done")?;
    }

    let raw = std::fs::read_to_string(&deck_path).context("read deck json")?;
    let mut deck: Vec<Value> = serde_json::from_str(&raw).context("parse deck json")?;
    println!("deck: {} slides", deck.len());

    // 1) 图片进素材库：牌组里的 `figure/x.png` 换成素材库 id。
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(&assets_path)?)?;
    let id = projects::create_project(
        &state,
        "大模型等关键技术在认知战上的实践运用".to_string(),
        std::fs::read_to_string(&deck_path).unwrap_or_default(),
    )
    .map_err(|e| anyhow::anyhow!("create project: {e}"))?;

    let mut mapping: Vec<(String, i64)> = Vec::new();
    let mut entries: Vec<(String, String)> = manifest
        .as_object()
        .expect("assets manifest is an object")
        .iter()
        .map(|(reference, path)| (reference.clone(), path.as_str().unwrap_or_default().to_string()))
        .collect();
    entries.sort();
    for (reference, file) in entries {
        let path = Path::new(&file);
        let data = std::fs::read(path).with_context(|| format!("read {file}"))?;
        let asset = media::import_media_asset(
            &state,
            media::ImportMediaRequest {
                project_id: id,
                slide_index: None,
                filename: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                mime_type: mime_for(path),
                data,
                media_type: "image".to_string(),
            },
        )
        .await;
        match asset {
            Ok(asset) => {
                println!("  {} -> media:{}", reference, asset.id);
                mapping.push((reference, asset.id));
            }
            Err(error) => eprintln!("  skip {reference}: {error}"),
        }
    }
    for slide in &mut deck {
        rewrite_references(slide, &mapping);
        slide["aspect_ratio"] = serde_json::to_value(ratio)?;
    }

    // 2) 入库前的契约校验走界面同一条服务路径：先把每页的错误都报出来，
    //    免得一次只看到一页、逐页往返。
    let schema = huanshu_core::editor_schema::editor_schema();
    let mut broken = 0;
    for (index, slide) in deck.iter().enumerate() {
        let errors = huanshu_core::slide_edit::semantic_errors(&schema, slide);
        if !errors.is_empty() {
            broken += 1;
            println!("  page {}: {}", index + 1, errors.join("；"));
        }
    }
    if broken > 0 {
        bail!("{broken} pages break the editor contract");
    }

    // 3) 入库。
    let json = serde_json::to_string_pretty(&deck)?;
    projects::update_project_aspect_ratio(&state, id, ratio).map_err(|e| anyhow::anyhow!("{e}"))?;
    projects::update_project_blueprints(&state, id, json).map_err(|e| anyhow::anyhow!("{e}"))?;
    println!("stored in project #{id}");

    // 4) 导出：PDF + 缩略图 + 可导入的 `.keynn`。
    let pdf = out_dir.join("讲稿-32x9.pdf");
    let report = export::export_pdf(&state, Some(id), None, pdf.display().to_string(), Some(theme.clone()))
        .map_err(|e| anyhow::anyhow!("export pdf: {e}"))?;
    println!(
        "pdf: {} pages, {} overflow, {} missing assets",
        report.pages,
        report.overflow_slides.len(),
        report.missing_assets.len()
    );
    for overflow in &report.overflow_slides {
        println!("  overflow: {overflow:?}");
    }
    for missing in &report.missing_assets {
        println!("  missing: {missing:?}");
    }

    let (slides, options, _) = export::prepare_export_values(
        &state,
        Some(id),
        None,
        Some(theme.clone()),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    let png_dir = out_dir.join("png");
    std::fs::create_dir_all(&png_dir)?;
    let pngs = export::renderer()
        .render_png(&slides, &options, 1920, None)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    for page in &pngs.pages {
        let file = png_dir.join(format!("page-{:02}.png", page.index + 1));
        std::fs::write(&file, &page.png)?;
        println!("  {}", file.display());
    }

    let keynn = out_dir.join("讲稿-32x9.keynn");
    let bytes = storage::export_project(&state, id, Some(false), None)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    std::fs::write(&keynn, &bytes)?;
    println!("keynn: {} ({} bytes)", keynn.display(), bytes.len());

    // 5) 回环验证：把刚导出的包再导进来（与应用「导入」同一条路径），
    //    确认牌组、素材与比例都还在。
    let imported = storage::import_project(&state, bytes, None)
        .map_err(|e| anyhow::anyhow!("import: {e}"))?;
    let project = projects::get_project(&state, imported).map_err(|e| anyhow::anyhow!("{e}"))?;
    let slides = huanshu_core::slide_v2::parse_deck(&project.blueprints_json)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!(
        "re-imported as project #{imported}: {} slides, ratio {:?}",
        slides.len(),
        project.aspect_ratio
    );
    let (imported_slides, imported_options, _) = export::prepare_export_values(
        &state,
        Some(imported),
        None,
        Some(theme.clone()),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    let imported_png = export::renderer()
        .render_png(&imported_slides, &imported_options, 640, None)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    println!(
        "re-imported deck renders {} pages, {} missing assets",
        imported_png.pages.len(),
        imported_png.missing_assets.len()
    );
    if !imported_png.missing_assets.is_empty() {
        bail!("the re-imported deck lost its images");
    }
    Ok(())
}

/// 把牌组里所有 `figure/x.png` 引用换成素材库 id。
fn rewrite_references(value: &mut Value, mapping: &[(String, i64)]) {
    match value {
        Value::String(text) => {
            if let Some((_, id)) = mapping.iter().find(|(reference, _)| reference == text) {
                *text = format!("media:{id}");
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_references(item, mapping);
            }
        }
        Value::Object(map) => {
            for value in map.values_mut() {
                rewrite_references(value, mapping);
            }
        }
        _ => {}
    }
}

fn mime_for(path: &Path) -> Option<String> {
    match path.extension()?.to_str()? {
        "png" => Some("image/png".into()),
        "jpg" | "jpeg" => Some("image/jpeg".into()),
        "webp" => Some("image/webp".into()),
        "svg" => Some("image/svg+xml".into()),
        _ => None,
    }
}
