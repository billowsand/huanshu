//! 模型服务设置：读取、保存与列出可用模型。
//!
//! 保存前会校验三个服务的代理设置；写盘失败时把内存里的设置还原，避免出现
//! 「界面显示已保存、磁盘上却是旧值」的状态。

use crate::config::{LlmSettings, ModelServiceSettings};
use crate::db;
use crate::lmstudio::LmStudioClient;
use crate::state::SharedState;

use super::Result;

pub fn get_settings(state: &SharedState) -> Result<LlmSettings> {
    let state = state.lock().unwrap();
    Ok(state.settings.clone())
}

/// 设置页要看的读取失败原因（`None` = 设置可信）。
///
/// 两种来源都算：启动时就没读出来（内存里那份是**默认值**），或者磁盘上的
/// `settings.json` 现在读不了 / 不是合法 JSON（界面上的设置与磁盘对不上）。
/// 两种情况都不许显示成正常设置、更不许保存回去——那是失败态，只能提示 + 重新加载。
pub fn read_error(state: &SharedState) -> Option<String> {
    let state = state.lock().unwrap();
    state
        .settings_load_error()
        .map(str::to_string)
        .or_else(|| state.settings_file_error())
}

/// 重新从磁盘读 `settings.json`（设置页的「重新加载」）。失败时状态里的设置不动。
pub fn reload_settings(state: &SharedState) -> Result<LlmSettings> {
    let mut state = state.lock().unwrap();
    state.reload_settings().map_err(|e| e.to_string())
}

pub fn save_settings(state: &SharedState, settings: LlmSettings) -> Result<()> {
    for (name, service) in [
        ("大语言模型", &settings.llm),
        ("向量模型", &settings.embedding),
        ("多模态模型", &settings.multimodal),
    ] {
        service
            .proxy
            .validate()
            .map_err(|e| format!("{name}: {e}"))?;
    }
    let mut state = state.lock().unwrap();
    let previous = std::mem::replace(&mut state.settings, settings);
    if let Err(error) = state.persist_settings() {
        state.settings = previous;
        return Err(error.to_string());
    }
    Ok(())
}

/// Lists the models the service offers. `service` overrides the saved one, which is
/// how the settings page tests a connection before saving it.
pub async fn list_models(
    state: &SharedState,
    target: Option<String>,
    service: Option<ModelServiceSettings>,
) -> Result<Vec<String>> {
    let service = if let Some(service) = service {
        service
    } else {
        let state = state.lock().unwrap();
        match target.as_deref().unwrap_or("llm") {
            "llm" => state.settings.llm.clone(),
            "embedding" => state.settings.embedding.clone(),
            "multimodal" => state.settings.multimodal.clone(),
            other => return Err(format!("unknown model target: {other}")),
        }
    };
    let client = LmStudioClient::from_service(&service).map_err(|e| e.to_string())?;
    client.list_models().await.map_err(|e| e.to_string())
}

/// 当前主题的 id。没设置过时返回 [`crate::themes::DEFAULT_THEME`]。
///
/// 存在 `app_settings` 的 `app_theme` 键里（键值表，不改表结构）。注意 Tauri 版的主题存在
/// WebView 的 localStorage 里，两边暂不同步。
pub fn get_app_theme(state: &SharedState) -> Result<String> {
    let state = state.lock().unwrap();
    let db = state.db.lock().unwrap();
    let stored = db::get_app_setting(&*db, APP_THEME_KEY)
        .map_err(|e| e.to_string())?
        .filter(|value| crate::themes::is_known_theme(value));
    Ok(stored.unwrap_or_else(|| crate::themes::DEFAULT_THEME.to_string()))
}

/// 保存当前主题。未知 id 拒绝——否则导出时会静默回落成另一个主题，用户看不出来。
pub fn set_app_theme(state: &SharedState, theme: &str) -> Result<()> {
    if !crate::themes::is_known_theme(theme) {
        return Err(format!(
            "未知主题 {theme}；可用：{}",
            crate::themes::APP_THEMES
                .iter()
                .map(|t| t.id)
                .collect::<Vec<_>>()
                .join(" / ")
        ));
    }
    let state = state.lock().unwrap();
    let db = state.db.lock().unwrap();
    db::set_app_setting(&*db, APP_THEME_KEY, theme).map_err(|e| e.to_string())
}

/// `app_settings` 表里存主题的键。
const APP_THEME_KEY: &str = "app_theme";

/// 配色是否跟随系统（Omarchy）主题。默认 Linux 为真，其余平台为假。
///
/// 这只影响**外壳配色**；幻灯片主题仍是 [`get_app_theme`] 返回的内置主题。
pub fn get_follow_system_theme(state: &SharedState) -> Result<bool> {
    let state = state.lock().unwrap();
    let db = state.db.lock().unwrap();
    let stored = db::get_app_setting(&*db, FOLLOW_SYSTEM_KEY).map_err(|e| e.to_string())?;
    Ok(match stored.as_deref() {
        Some("1") | Some("true") => true,
        Some("0") | Some("false") => false,
        _ => cfg!(target_os = "linux"),
    })
}

/// 保存「跟随系统主题」偏好。
pub fn set_follow_system_theme(state: &SharedState, follow: bool) -> Result<()> {
    let state = state.lock().unwrap();
    let db = state.db.lock().unwrap();
    db::set_app_setting(&*db, FOLLOW_SYSTEM_KEY, if follow { "1" } else { "0" })
        .map_err(|e| e.to_string())
}

/// `app_settings` 表里存「跟随系统主题」的键。
const FOLLOW_SYSTEM_KEY: &str = "app_follow_system_theme";
