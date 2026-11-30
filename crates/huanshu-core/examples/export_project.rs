//! 把一个项目导出成未加密的 `.keynn` 包（不打开窗口，便于验收后交付）。
//!
//! ```text
//! cargo run -p huanshu-core --example export_project -- <目录> <项目 id> <输出.keynn>
//! ```
//!
//! 目录是 `HUANSHU_HOME`（隔离数据目录）；包内是项目、牌组与素材，可直接在应用里导入。

use std::path::PathBuf;

use anyhow::{Context, Result};
use huanshu_core::services::storage;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let home = PathBuf::from(
        args.next()
            .context("usage: export_project <home> <id> <out>")?,
    );
    let project_id: i64 = args
        .next()
        .context("project id")?
        .parse()
        .context("project id must be a number")?;
    let output = PathBuf::from(args.next().context("output path")?);

    unsafe { std::env::set_var("HUANSHU_HOME", &home) };
    let state: huanshu_core::state::SharedState =
        std::sync::Mutex::new(huanshu_core::AppState::load());

    let bytes = storage::export_project(&state, project_id, Some(false), None)
        .map_err(anyhow::Error::msg)?;
    std::fs::write(&output, &bytes).with_context(|| format!("write {}", output.display()))?;
    println!(
        "exported project {project_id} → {} ({} bytes)",
        output.display(),
        bytes.len()
    );
    Ok(())
}
