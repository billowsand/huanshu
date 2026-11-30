//! 不打开窗口，把一个 Markdown 文稿生成成牌组，写进**隔离目录**（`HUANSHU_HOME`）。
//!
//! ```text
//! cargo run -p huanshu-core --example generate_deck -- <目录> <文稿.md> [名称] [ratio_32x9] [主题]
//! ```
//!
//! 目录里必须有该目录的数据库与 `data/settings.json`（模型服务配置），示例本身不写 SQL：
//! 建项目、设比例、生成、落库全走 `services`，与界面同一条路径。脚本只用于真机验收，
//! **不要指向真实数据目录**。

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use huanshu_core::events::{CoreEvent, EventSink};
use huanshu_core::services::media::{self, ImportMediaRequest};
use huanshu_core::services::{generation, projects, settings};
use huanshu_core::state::SharedState;
use huanshu_core::types::AspectRatio;

/// 文稿里 `![说明](相对路径)` 指向的图片全部导入素材库，返回改写后的文稿。
///
/// 生成器只认 `media:<id>` 引用；导入后图片尺寸也进了 `media_assets`，规划阶段据此
/// 选择图文构图。导入失败（格式不认识/文件丢失）时保留原引用，交给渲染期报缺图。
fn import_markdown_images(
    state: &SharedState,
    project_id: i64,
    markdown: &str,
    base_dir: &std::path::Path,
) -> Result<(String, usize)> {
    let mut out = markdown.to_string();
    let mut imported = 0usize;
    let mut seen = std::collections::HashMap::<String, String>::new();

    for (alt, reference) in markdown_image_refs(markdown) {
        if reference.starts_with("media:") || reference.starts_with("http") {
            continue;
        }
        let path = base_dir.join(&reference);
        if !path.is_file() {
            eprintln!("[images] missing {reference}; leaving the reference as-is");
            continue;
        }
        let id = if let Some(id) = seen.get(&reference) {
            id.clone()
        } else {
            let data =
                std::fs::read(&path).with_context(|| format!("read image {}", path.display()))?;
            let request = ImportMediaRequest {
                project_id,
                slide_index: None,
                filename: path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| reference.clone()),
                mime_type: image_mime(&path).map(str::to_string),
                data,
                media_type: "image".to_string(),
            };
            let runtime = tokio::runtime::Runtime::new()?;
            let asset = runtime
                .block_on(media::import_media_asset(state, request))
                .map_err(anyhow::Error::msg)?;
            println!(
                "[images] {} → media:{} ({}×{}, caption {:?})",
                reference,
                asset.id,
                asset.width.unwrap_or(0),
                asset.height.unwrap_or(0),
                asset.caption.as_deref().unwrap_or("")
            );
            let id = format!("media:{}", asset.id);
            seen.insert(reference.clone(), id.clone());
            id
        };
        out = out.replace(&format!("]({reference})"), &format!("]({id})"));
        // 同一张图在正文里可能出现多次，全部替换。
        while out.contains(&format!("]({reference})")) {
            out = out.replace(&format!("]({reference})"), &format!("]({id})"));
        }
        imported += 1;
        let _ = alt;
    }
    Ok((out, imported))
}

fn markdown_image_refs(markdown: &str) -> Vec<(String, String)> {
    let mut refs = Vec::new();
    for line in markdown.lines() {
        let Some(rest) = line.trim().strip_prefix("![") else {
            continue;
        };
        let Some(close) = rest.find("](") else {
            continue;
        };
        let alt = rest[..close].to_string();
        let after = &rest[close + 2..];
        let Some(end) = after.rfind(')') else {
            continue;
        };
        let reference = after[..end]
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        if !reference.is_empty() {
            refs.push((alt, reference));
        }
    }
    refs
}

fn image_mime(path: &std::path::Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        Some("gif") => Some("image/gif"),
        Some("bmp") => Some("image/bmp"),
        _ => None,
    }
}

/// 把生成事件压成一行：进度、每页状态、错误。
struct Printer;

impl EventSink for Printer {
    fn emit(&self, event: CoreEvent) {
        let (name, payload) = event.wire();
        match name {
            "gen:progress" => {
                let stage = payload.get("stage").and_then(|v| v.as_str()).unwrap_or("");
                let message = payload
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let progress = payload
                    .get("progress")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                println!("[progress] {:>5.1}% {stage} {message}", progress * 100.0);
            }
            "gen:page_status" => {
                let status = payload.get("status").and_then(|v| v.as_str()).unwrap_or("");
                if status == "done" || status == "error" {
                    let index = payload
                        .get("slide_index")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    println!("[page {}] {status}", index + 1);
                }
            }
            "gen:error" => println!("[error] {payload}"),
            _ => {}
        }
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let home = PathBuf::from(
        args.next()
            .context("usage: generate_deck <home> <markdown> [name] [aspect] [theme]")?,
    );
    let markdown_path = PathBuf::from(args.next().context("markdown path")?);
    let name = args.next().unwrap_or_else(|| "生成验收".to_string());
    let aspect = match args.next().as_deref() {
        Some("ratio_32x9") => AspectRatio::Ratio32x9,
        Some("ratio_48x9") => AspectRatio::Ratio48x9,
        _ => AspectRatio::Ratio16x9,
    };
    let theme = args.next().unwrap_or_else(|| "dark-yellow".to_string());

    let markdown = std::fs::read_to_string(&markdown_path)
        .with_context(|| format!("read {}", markdown_path.display()))?;

    // 让本进程落在沙箱里：`AppState::load()` 读 `HUANSHU_HOME`。
    unsafe { std::env::set_var("HUANSHU_HOME", &home) };
    let state: SharedState = std::sync::Mutex::new(huanshu_core::AppState::load());
    println!(
        "data directory: {}",
        state.lock().unwrap().app_settings.data_dir
    );

    let project_id = projects::create_project(&state, name.clone(), markdown.clone())
        .map_err(anyhow::Error::msg)?;
    projects::update_project_aspect_ratio(&state, project_id, aspect)
        .map_err(anyhow::Error::msg)?;

    // 文稿配图先入素材库，引用改写成 media:<id>；项目内容同步改写，重新打开时也能预览。
    let base_dir = markdown_path
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let (markdown, imported) = import_markdown_images(&state, project_id, &markdown, &base_dir)?;
    if imported > 0 {
        projects::update_project_content(&state, project_id, name.clone(), markdown.clone())
            .map_err(anyhow::Error::msg)?;
    }

    projects::open_project(&state, project_id).map_err(anyhow::Error::msg)?;
    let _ = settings::set_app_theme(&state, &theme);
    println!("project {project_id} created ({aspect:?}, theme {theme}, {imported} images)");

    // 有 H3 的文稿按「H2 = 章节 / H3 = 内容页」生成，H2 自动变成章节导览页。
    let granularity = if markdown.lines().any(|line| line.starts_with("### ")) {
        "h3"
    } else {
        "h2"
    };
    let runtime = tokio::runtime::Runtime::new()?;
    let slides = runtime
        .block_on(generation::generate_slides(
            Arc::new(Printer),
            &state,
            markdown,
            None,
            Some(granularity.to_string()),
            Some(aspect),
        ))
        .map_err(anyhow::Error::msg)?;
    println!("generated {slides} slides for project {project_id}");
    Ok(())
}
