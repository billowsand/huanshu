//! Omarchy 当前主题（Linux / Wayland 桌面）。
//!
//! Omarchy 把「正在生效的主题」整份复制到状态目录，主题文件本身就是配色表：
//!
//! - `$XDG_STATE_HOME/omarchy/current/theme/colors.toml`（默认 `~/.local/state/...`）
//! - 同级的 `theme.name`（主题 slug，如 `ristretto`）
//!
//! 旧版 Omarchy 把它放在 `~/.config/omarchy/current/`，两个位置都找。
//! `colors.toml` 是扁平的 `key = "value"`，只有几十行，这里直接解析，不引入 toml 依赖；
//! 真正的主题切换由 [`super::watch_system_theme`] 轮询发现。
//!
//! 外壳只取配色（`StudioColors`）与编辑器高亮；**版式与幻灯片主题仍是用户选的内置主题**
//! （见 `theme::apply`），所以 `Studio.theme` 不会变成这里的东西。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gpui_kit::{rgba, Hsla};

use super::StudioColors;

/// Omarchy `colors.toml` 里外壳用得上的颜色（0xRRGGBBAA）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmarchyPalette {
    /// 主题 slug（`theme.name` 的内容），显示用。
    pub slug: String,
    pub dark: bool,
    pub background: u32,
    pub dark_background: u32,
    pub darker_background: u32,
    pub lighter_background: u32,
    pub foreground: u32,
    pub muted: u32,
    /// 终端选区色（编辑器选区用）。
    pub selection: u32,
    pub accent: u32,
    pub red: u32,
    pub green: u32,
    pub yellow: u32,
    pub orange: u32,
    pub cyan: u32,
    pub blue: u32,
    pub magenta: u32,
}

impl OmarchyPalette {
    /// 映射成 Studio 外壳的 token。
    ///
    /// 取 `background` 当窗口底、`dark_background` / `darker_background` 当面板层，
    /// 边框与悬停面从前景 / 背景混合出来（`selection` 是终端选区色，用在边框上太抢眼）。
    /// 强调色用 Omarchy 的 `accent`，语义色沿用 red / green / yellow。
    pub fn colors(&self) -> StudioColors {
        let c = |value: u32| -> Hsla { rgba(value).into() };
        let bg = self.background;
        let fg = self.foreground;
        let border = mix(bg, fg, if self.dark { 0.16 } else { 0.20 });
        let border_hover = mix(bg, fg, if self.dark { 0.38 } else { 0.42 });
        let surface = mix(bg, fg, if self.dark { 0.09 } else { 0.07 });
        let accent = self.accent;
        let primary_light = if self.dark {
            mix(accent, 0xffffffff, 0.22)
        } else {
            mix(accent, 0x000000ff, 0.18)
        };
        StudioColors {
            bg: c(bg),
            panel: c(self.dark_background),
            panel_2: c(self.darker_background),
            surface: c(surface),
            border: c(border),
            border_hover: c(border_hover),
            text: c(fg),
            muted: c(self.muted),
            primary: c(accent),
            primary_light: c(primary_light),
            // 强调色上的文字用窗口底色：暗色主题是深底亮字，浅色主题是亮底深字。
            primary_contrast: c(bg),
            primary_bg: c(with_alpha(accent, 0x24)),
            primary_border: c(with_alpha(accent, 0x61)),
            success: c(self.green),
            success_bg: c(with_alpha(self.green, 0x24)),
            error: c(self.red),
            error_bg: c(with_alpha(self.red, 0x24)),
            error_border: c(with_alpha(self.red, 0x61)),
            warning: c(self.yellow),
            warning_bg: c(with_alpha(self.yellow, 0x24)),
            warning_border: c(with_alpha(self.yellow, 0x61)),
        }
    }
}

/// 当前 Omarchy 主题；非 Linux 或系统不是 Omarchy 时为 `None`。
pub fn current() -> Option<OmarchyPalette> {
    #[cfg(target_os = "linux")]
    {
        for base in candidates() {
            if let Some(palette) = read_theme(&base) {
                return Some(palette);
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// 本机是不是有 Omarchy 的当前主题（只看文件在不在，不读内容；界面每帧都可以调）。
pub fn available() -> bool {
    #[cfg(target_os = "linux")]
    {
        candidates()
            .iter()
            .any(|base| base.join("theme/colors.toml").is_file())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[cfg(target_os = "linux")]
fn candidates() -> Vec<PathBuf> {
    let mut bases = Vec::new();
    if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
        bases.push(PathBuf::from(state).join("omarchy/current"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        bases.push(PathBuf::from(home).join(".local/state/omarchy/current"));
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        bases.push(PathBuf::from(config).join("omarchy/current"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        bases.push(PathBuf::from(home).join(".config/omarchy/current"));
    }
    bases
}

#[cfg(target_os = "linux")]
fn read_theme(base: &Path) -> Option<OmarchyPalette> {
    let theme_dir = base.join("theme");
    let colors = std::fs::read_to_string(theme_dir.join("colors.toml")).ok()?;
    let slug = std::fs::read_to_string(base.join("theme.name"))
        .ok()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            theme_dir
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "omarchy".to_string());
    parse(&colors, &slug)
}

/// 解析 `colors.toml`。扁平的 `key = "value"`，兼容 `#` 注释与未加引号的值。
fn parse(colors: &str, slug: &str) -> Option<OmarchyPalette> {
    let values = parse_values(colors);
    let get = |key: &str| values.get(key).and_then(|value| parse_color(value));
    let background = get("background")?;
    let foreground = get("foreground")?;
    let accent = get("accent").or_else(|| get("blue"))?;
    let dark = match values.get("mode").map(String::as_str) {
        Some("dark") => true,
        Some("light") => false,
        // 没有 mode（旧主题）时按背景亮度判断。
        _ => luminance(background) < 0.5,
    };
    let muted = get("muted").unwrap_or_else(|| mix(background, foreground, 0.45));
    Some(OmarchyPalette {
        slug: slug.to_string(),
        dark,
        background,
        dark_background: get("dark_background").unwrap_or(background),
        darker_background: get("darker_background").unwrap_or(background),
        lighter_background: get("lighter_background").unwrap_or(background),
        foreground,
        muted,
        selection: get("selection").unwrap_or_else(|| mix(background, foreground, 0.22)),
        accent,
        red: get("red").unwrap_or(muted),
        green: get("green").unwrap_or(muted),
        yellow: get("yellow").unwrap_or(muted),
        orange: get("orange").unwrap_or(accent),
        cyan: get("cyan").unwrap_or(muted),
        blue: get("blue").unwrap_or(accent),
        magenta: get("magenta").unwrap_or(muted),
    })
}

fn parse_values(colors: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for raw in colors.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        // 值一律是带引号的字符串；去掉引号后再截掉行尾注释。
        // 没加引号时只取第一个词，避免把 `#rrggbb` 里的 `#` 当注释起点。
        let value = value.trim();
        let value = match value.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or(rest),
            None => value.split_whitespace().next().unwrap_or(value),
        };
        values.insert(key.to_string(), value.trim().to_string());
    }
    values
}

/// `#rrggbb` / `#rrggbbaa` → 0xRRGGBBAA。
fn parse_color(value: &str) -> Option<u32> {
    let hex = value.trim().trim_start_matches('#');
    if !matches!(hex.len(), 6 | 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel =
        |index: usize| -> Option<u32> { u32::from_str_radix(&hex[index..index + 2], 16).ok() };
    let r = channel(0)?;
    let g = channel(2)?;
    let b = channel(4)?;
    let a = if hex.len() == 8 { channel(6)? } else { 0xff };
    Some((r << 24) | (g << 16) | (b << 8) | a)
}

fn with_alpha(color: u32, alpha: u32) -> u32 {
    (color & 0xffffff00) | alpha
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| -> u32 {
        let a = ((a >> shift) & 0xff) as f32;
        let b = ((b >> shift) & 0xff) as f32;
        (a + (b - a) * t).round() as u32
    };
    (channel(24) << 24) | (channel(16) << 16) | (channel(8) << 8) | 0xff
}

fn luminance(color: u32) -> f32 {
    let r = ((color >> 24) & 0xff) as f32 / 255.0;
    let g = ((color >> 16) & 0xff) as f32 / 255.0;
    let b = ((color >> 8) & 0xff) as f32 / 255.0;
    0.299 * r + 0.587 * g + 0.114 * b
}

#[cfg(test)]
mod tests {
    use super::*;

    const RISTRETTO: &str = r##"
mode = "dark"

accent = "#f38d70"
selection = "#403e41"
muted = "#72696a"

background = "#2c2525"
dark_background = "#211b1b"
darker_background = "#181414"
lighter_background = "#3d2f2a"

foreground = "#e6d9db"

red = "#fd6883"
yellow = "#f9cc6c"
green = "#adda78"
cyan = "#85dacc"
blue = "#f38d70"
magenta = "#a8a9eb"
"##;

    #[test]
    fn parses_a_dark_omarchy_theme() {
        let palette = parse(RISTRETTO, "ristretto").expect("parse");
        assert_eq!(palette.slug, "ristretto");
        assert!(palette.dark);
        assert_eq!(palette.background, 0x2c2525ff);
        assert_eq!(palette.accent, 0xf38d70ff);
        assert_eq!(palette.green, 0xadda78ff);
    }

    #[test]
    fn hex_colors_accept_six_and_eight_digits() {
        assert_eq!(parse_color("#abcdef"), Some(0xabcdefff));
        assert_eq!(parse_color("abcdef80"), Some(0xabcdef80));
        assert_eq!(parse_color("#abc"), None);
        assert_eq!(parse_color("not-a-color"), None);
    }

    #[test]
    fn a_light_theme_gets_a_light_window_background() {
        let light = r##"
mode = "light"
accent = "#1e66f5"
background = "#eff1f5"
dark_background = "#e3e4e8"
darker_background = "#d7d8dc"
lighter_background = "#dce0e8"
foreground = "#4c4f69"
muted = "#acb0be"
"##;
        let palette = parse(light, "catppuccin-latte").expect("parse");
        assert!(!palette.dark);
        let colors = palette.colors();
        // 浅色主题的强调色上仍然用浅底文字（取窗口背景），不能是深色。
        assert!(colors.primary_contrast.l > colors.primary.l);
        assert!(colors.bg.l > colors.text.l);
    }

    #[test]
    fn mode_falls_back_to_background_luminance() {
        let dark = r##"
background = "#101010"
foreground = "#eeeeee"
accent = "#f38d70"
"##;
        assert!(parse(dark, "old-dark").expect("parse").dark);
        let light = r##"
background = "#fafafa"
foreground = "#111111"
accent = "#1e66f5"
"##;
        assert!(!parse(light, "old-light").expect("parse").dark);
    }

    #[test]
    fn missing_panels_fall_back_to_the_window_background() {
        let minimal = r##"
mode = "dark"
background = "#202020"
foreground = "#f0f0f0"
accent = "#50c0ff"
"##;
        let palette = parse(minimal, "minimal").expect("parse");
        assert_eq!(palette.dark_background, palette.background);
        assert_eq!(palette.darker_background, palette.background);
        assert_eq!(palette.blue, palette.accent);
    }
}
