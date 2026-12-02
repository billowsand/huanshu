//! 播放器自己的设置：主题、拉伸模式、最近打开。
//!
//! 与编辑器的设置分开存（`<data_dir>/player.json`），播放器**不碰数据库**：
//! 首次运行标记、项目、素材库都与它无关。字体仍然优先用编辑器那份
//! （`state::load_bootstrap_settings`，只读 settings.json），这样 `.keynn` 播放出来
//! 的字与作者当时看到的一致。

use std::path::PathBuf;

use huanshu_core::types::FontSettings;
use serde::{Deserialize, Deserializer, Serialize};

/// 舞台的三种铺法。默认铺满（原版演示的默认就是拉伸）。
///
/// 旧的「裁切铺满」（`cover`）已移除：它只是等比放大后裁边，现场不如
/// 等比/补边直观。旧设置里的 `cover` 在读档时落到 [`StretchMode::Pad`]，
/// 不裁掉任何内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StretchMode {
    /// 等比缩到能放下，四周留黑边。
    Contain,
    /// 双向拉伸铺满，比例会失真 —— 原版演示里的「拉伸」。
    #[default]
    Fill,
    /// 等比放下，空白处填主题底色（不留黑边）。
    Pad,
}

impl<'de> Deserialize<'de> for StretchMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "contain" => StretchMode::Contain,
            "fill" => StretchMode::Fill,
            "pad" => StretchMode::Pad,
            // 已删除的模式：等比留边、不裁切是更安全的落点。
            "cover" => StretchMode::Pad,
            other => {
                eprintln!("[player] 不认识的铺法 {other}，改用拉伸");
                StretchMode::Fill
            }
        })
    }
}

impl StretchMode {
    pub const ALL: [StretchMode; 3] = [
        StretchMode::Contain,
        StretchMode::Fill,
        StretchMode::Pad,
    ];

    /// `S` 键与按钮的循环顺序。
    pub fn next(self) -> Self {
        match self {
            StretchMode::Contain => StretchMode::Fill,
            StretchMode::Fill => StretchMode::Pad,
            StretchMode::Pad => StretchMode::Contain,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            StretchMode::Contain => StretchMode::Pad,
            StretchMode::Fill => StretchMode::Contain,
            StretchMode::Pad => StretchMode::Fill,
        }
    }

    /// 按钮提示与状态文字。
    pub fn label(self) -> &'static str {
        match self {
            StretchMode::Contain => "等比",
            StretchMode::Fill => "拉伸",
            StretchMode::Pad => "补边",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            StretchMode::Contain => "等比缩放到完整可见，四周留黑边 (S)",
            StretchMode::Fill => "拉伸铺满屏幕（比例会失真）(S)",
            StretchMode::Pad => "等比缩放到完整可见，空白填主题底色 (S)",
        }
    }

    /// 图标沿用 Carbon 里语义最接近的那一个。
    pub fn icon(self) -> &'static str {
        match self {
            StretchMode::Contain => "fit-to-width",
            StretchMode::Fill => "fit-to-screen",
            StretchMode::Pad => "border-full",
        }
    }
}

/// 播放器设置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 外壳主题 id（与 `huanshu_core::themes::APP_THEMES` 同一组）。
    pub theme: String,
    pub stretch: StretchMode,
    /// 幻灯片字体（标题 / 副标题 / 正文 / …）。`.keynn` 用它现渲染；
    /// PDF 是成品画面，不受影响。
    pub fonts: FontSettings,
    /// 最近打开的文件，最新的在前。
    pub recent: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: huanshu_core::themes::DEFAULT_THEME.to_string(),
            stretch: StretchMode::default(),
            fonts: FontSettings::default(),
            recent: Vec::new(),
        }
    }
}

/// 最近打开最多留这么多条。
const RECENT_MAX: usize = 8;

impl Settings {
    pub fn path() -> PathBuf {
        huanshu_core::state::default_data_dir().join("player.json")
    }

    /// 读不到或解析失败就用默认值：播放器不该因为设置坏了打不开。
    ///
    /// 旧版 `player.json` 没有 `fonts` 字段（当时借用编辑器的字体设置），
    /// 读档时从 `bootstrap.json` 迁一次；之后字体只认播放器自己的设置。
    pub fn load() -> Self {
        let bootstrap_fonts = || {
            huanshu_core::state::load_bootstrap_settings()
                .map(|settings| settings.fonts)
                .unwrap_or_default()
        };
        let Ok(text) = std::fs::read_to_string(Self::path()) else {
            let mut settings = Self::default();
            settings.fonts = bootstrap_fonts();
            settings.fonts.normalize();
            return settings;
        };
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("[player] 设置读取失败，用默认值：{error}");
                let mut settings = Self::default();
                settings.fonts = bootstrap_fonts();
                settings.fonts.normalize();
                return settings;
            }
        };
        let has_fonts = value.get("fonts").is_some();
        let mut settings: Self = serde_json::from_value(value).unwrap_or_default();
        if !has_fonts {
            settings.fonts = bootstrap_fonts();
        }
        settings.fonts.normalize();
        settings
    }

    /// 写失败只记一行日志：现场播放不该被一个只读的配置目录挡住。
    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(dir) {
                eprintln!("[player] 建设置目录失败：{error}");
                return;
            }
        }
        match serde_json::to_string_pretty(self) {
            Ok(text) => {
                if let Err(error) = std::fs::write(&path, text) {
                    eprintln!("[player] 写设置失败：{error}");
                }
            }
            Err(error) => eprintln!("[player] 序列化设置失败：{error}"),
        }
    }

    /// 记一条「最近打开」。同一个文件只留最新的一条。
    ///
    /// 这里**不做 `canonicalize`**：Windows 上它会给出 `\\?\C:\…` 前缀，显示出来很丑，
    /// 而播放器本来就接受任何能读到的路径。去重按字符串相等即可（自己记的条目口径一致）。
    pub fn push_recent(&mut self, path: &std::path::Path) {
        self.recent.retain(|existing| existing != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(RECENT_MAX);
    }

    /// 去掉已经不存在的文件（最近列表里常见的残留）。
    pub fn prune_recent(&mut self) {
        self.recent.retain(|path| path.exists());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretch_cycles_cover_all_three_modes() {
        let mut mode = StretchMode::Contain;
        for _ in 0..3 {
            mode = mode.next();
        }
        assert_eq!(mode, StretchMode::Contain);
        for mode in StretchMode::ALL {
            assert_eq!(mode.next().prev(), mode);
        }
    }

    #[test]
    fn recent_keeps_the_newest_and_drops_duplicates() {
        let mut settings = Settings::default();
        let a = std::env::temp_dir().join("player-recent-a.pdf");
        let b = std::env::temp_dir().join("player-recent-b.pdf");
        settings.push_recent(&a);
        settings.push_recent(&b);
        settings.push_recent(&a);
        assert_eq!(settings.recent.len(), 2, "{:?}", settings.recent);
        assert!(settings.recent[0].ends_with("player-recent-a.pdf"));
    }

    #[test]
    fn unknown_fields_and_missing_ones_still_load() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"dark-blue"}"#).unwrap();
        assert_eq!(settings.theme, "dark-blue");
        assert_eq!(settings.stretch, StretchMode::Fill);
        let old: Settings = serde_json::from_str(r#"{"stretch":"cover","future":1}"#).unwrap();
        assert_eq!(old.stretch, StretchMode::Pad);
        let unknown: Settings = serde_json::from_str(r#"{"stretch":"zoom"}"#).unwrap();
        assert_eq!(unknown.stretch, StretchMode::Fill);
        assert_eq!(unknown.fonts, FontSettings::default());
    }

    #[test]
    fn fonts_round_trip_through_player_json() {
        let mut settings = Settings::default();
        settings.fonts.title = "Source Han Serif SC".to_string();
        let text = serde_json::to_string(&settings).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.fonts.title, "Source Han Serif SC");
    }
}
