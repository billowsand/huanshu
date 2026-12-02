//! `.keynn` 播放：从幻术的工程包里读牌组与素材，用 Typst 现渲染。
//!
//! 包格式与 `huanshu_core::services::storage` 的导出侧一致：
//! `manifest.json` + `content/project.json`（比例、名称）+ `content/blueprints.json`（牌组）
//! + `content/media.json`（素材元数据）+ `content/media/images/<filename>`（图片本体）。
//! 加密包外面还有一层 AES-256-GCM（`CryptoService`）。
//!
//! 与 PDF 的区别：`.keynn` 是**源数据**，所以换主题会重新渲染幻灯片；PDF 是成品画面，
//! 换主题只换播放器外壳。拉伸也退化成「按宽度出图 + 舞台贴满」（Typst 只能等比出图），
//! 与编辑器里的演示一致。

use std::path::Path;

use huanshu_core::services::export;
use huanshu_core::types::FontSettings;
use slide_typst::{Assets, FontRoles};

use super::source::{DocumentInfo, PageInfo, Raster, RasterRequest};

/// 打开一份 `.keynn` 需要的东西。
pub struct DeckDocument {
    pub(crate) info: DocumentInfo,
    /// 已迁移成 v2（`layout + elements[]`）的牌组；不会随主题变化。
    slides: Vec<serde_json::Value>,
    /// 项目比例（与 core 的导出规则一致：项目优先，缺省取第一页）。
    aspect_ratio: String,
    options_theme: String,
    font_roles: FontRoles,
    title: String,
    assets: Assets,
}

impl DeckDocument {
    /// 这个 `.keynn` 是不是加密包（外面的 AES-GCM 头）。播放器要在打开前先问密码。
    pub fn is_encrypted(path: &Path) -> bool {
        std::fs::read(path)
            .map(|bytes| huanshu_core::crypto::CryptoService::is_encrypted(&bytes))
            .unwrap_or(false)
    }

    pub fn open(
        path: &Path,
        password: Option<String>,
        fonts: &FontSettings,
    ) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("读取失败：{error}"))?;
        let data = if huanshu_core::crypto::CryptoService::is_encrypted(&bytes) {
            let password = password
                .ok_or_else(|| "这是加密的 .keynn，需要密码".to_string())?;
            huanshu_core::crypto::CryptoService::decrypt(&bytes, &password)?
        } else {
            bytes
        };

        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data))
            .map_err(|error| format!("不是有效的 .keynn：{error}"))?;

        let mut read = |name: &str| -> Result<String, String> {
            use std::io::Read as _;
            let mut entry = archive
                .by_name(name)
                .map_err(|error| format!("包里缺少 {name}：{error}"))?;
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|error| format!("读取 {name} 失败：{error}"))?;
            Ok(text)
        };

        let project: serde_json::Value =
            serde_json::from_str(&read("content/project.json")?).map_err(|e| e.to_string())?;
        let title = project
            .get("name")
            .and_then(|name| name.as_str())
            .unwrap_or("未命名")
            .to_string();
        let slides: Vec<serde_json::Value> =
            serde_json::from_str(&read("content/blueprints.json")?).map_err(|e| e.to_string())?;
        if slides.is_empty() {
            return Err("这份牌组没有页面".to_string());
        }
        // 与 `services::export::prepare_export_values` 同一条规则：项目比例优先，
        // 缺省回落到第一页。不能按每页自己的字段算 —— 项目改过比例后旧页面的
        // `aspect_ratio` 会留在旧值上，舞台和画面就会对不上。
        let aspect_ratio = project
            .get("aspect_ratio")
            .and_then(|ratio| ratio.as_str())
            .or_else(|| {
                slides
                    .first()
                    .and_then(|slide| slide.get("aspect_ratio"))
                    .and_then(|ratio| ratio.as_str())
            })
            .unwrap_or("ratio_16x9")
            .to_string();

        // 与导出/预览同一条路：先把 v1 牌组迁成 v2（`layout + elements[]`）再交给 Typst。
        // 迁移与主题无关，只做一次，翻页时不再克隆整副牌组。
        let deck =
            huanshu_core::slide_v2::migrate_deck(&serde_json::Value::Array(slides));
        let slides: Vec<serde_json::Value> = deck.as_array().cloned().unwrap_or_default();
        if slides.is_empty() {
            return Err("这份牌组没有页面".to_string());
        }

        // 素材：`content/media.json` 给 id 与文件名，图片本体按 `<images>/<filename>` 取。
        let media: Vec<serde_json::Value> = read("content/media.json")
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let mut assets = Assets::new();
        for asset in &media {
            let Some(id) = asset.get("id").and_then(|id| id.as_i64()) else {
                continue;
            };
            let Some(filename) = asset.get("filename").and_then(|name| name.as_str()) else {
                continue;
            };
            let entry_name = format!("content/media/images/{filename}");
            let Ok(mut entry) = archive.by_name(&entry_name) else {
                continue;
            };
            use std::io::Read as _;
            let mut buffer = Vec::new();
            if entry.read_to_end(&mut buffer).is_err() {
                continue;
            }
            assets.insert_bytes(format!("media:{id}"), buffer);
        }

        // 所有页共用项目比例：Typst 编译时用的就是 `ExportOptions.aspect_ratio`，
        // 不能再按每页字段单独定舞台。
        let page_aspect = aspect_of(&aspect_ratio);
        let pages = (0..slides.len())
            .map(|_| PageInfo {
                width: 1920.0,
                height: 1920.0 * page_aspect,
            })
            .collect::<Vec<_>>();

        Ok(Self {
            info: DocumentInfo {
                title: title.clone(),
                pages,
                kind: super::source::SourceKind::Deck,
            },
            slides,
            aspect_ratio,
            options_theme: huanshu_core::themes::DEFAULT_THEME.to_string(),
            font_roles: export::font_roles(&fonts),
            title,
            assets,
        })
    }

    /// 换主题：下一次渲染就用新的（调用方会清掉已缓存的图）。
    pub fn set_theme(&mut self, theme: &str) {
        self.options_theme = theme.to_string();
    }

    /// 换字体：下一次渲染就用新的（调用方会清掉已缓存的图）。
    pub fn set_fonts(&mut self, fonts: &FontSettings) {
        self.font_roles = export::font_roles(fonts);
    }

    pub fn render(&mut self, request: &RasterRequest) -> Result<Raster, String> {
        let options = slide_typst::ExportOptions {
            theme: self.options_theme.clone(),
            aspect_ratio: self.aspect_ratio.clone(),
            fonts: self.font_roles.clone(),
            title: Some(self.title.clone()),
            assets: self.assets.clone(),
        };
        let width = request.width.max(64);
        let only = [request.page];
        let rendered = export::renderer()
            .render_pixels(&self.slides, &options, width, Some(&only))
            .map_err(|error| error.to_string())?;
        let page = rendered
            .pages
            .into_iter()
            .next()
            .ok_or_else(|| "这一页没有渲染结果".to_string())?;
        Ok(Raster {
            width: page.width,
            height: page.height,
            pixels: page.pixels,
        })
    }
}

/// `ratio_16x9` → 0.5625（高 / 宽）。
fn aspect_of(ratio: &str) -> f32 {
    match ratio {
        "ratio_32x9" => 9.0 / 32.0,
        "ratio_48x9" => 9.0 / 48.0,
        "ratio_4x3" => 0.75,
        _ => 9.0 / 16.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_ids_map_to_ratios() {
        assert!((aspect_of("ratio_16x9") - 0.5625).abs() < 1e-6);
        assert!((aspect_of("ratio_32x9") - 0.28125).abs() < 1e-6);
        assert!((aspect_of("nonsense") - 0.5625).abs() < 1e-6);
    }

    /// 造一份最小但合法的 `.keynn`（与 core 导出侧同一个目录结构）。
    fn write_deck(path: &Path) {
        use std::io::Write as _;
        let mut buffer = Vec::new();
        {
            let cursor = std::io::Cursor::new(&mut buffer);
            let mut zip = zip::ZipWriter::new(cursor);
            let options = zip::write::SimpleFileOptions::default();
            for (name, body) in [
                ("manifest.json", r#"{"version":"1.0","project_name":"测试","exported_at":0}"#),
                (
                    "content/project.json",
                    r#"{"name":"测试牌组","aspect_ratio":"ratio_16x9"}"#,
                ),
                (
                    "content/blueprints.json",
                    r#"[{"title":"封面","kind":"cover"}]"#,
                ),
                ("content/media.json", "[]"),
            ] {
                zip.start_file(name, options).unwrap();
                zip.write_all(body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        std::fs::write(path, buffer).unwrap();
    }

    #[test]
    fn plain_and_encrypted_packages_open_with_the_right_password() {
        let dir = std::env::temp_dir().join("huanshu-player-keynn-test");
        std::fs::create_dir_all(&dir).unwrap();
        let plain = dir.join("deck.keynn");
        write_deck(&plain);

        let deck = DeckDocument::open(&plain, None, &FontSettings::default()).unwrap();
        assert_eq!(deck.info.title, "测试牌组");
        assert_eq!(deck.info.pages.len(), 1);
        assert!(!DeckDocument::is_encrypted(&plain));

        let bytes = std::fs::read(&plain).unwrap();
        let password = "Kx7-test-password";
        let encrypted =
            huanshu_core::crypto::CryptoService::encrypt(&bytes, password, "deck.keynn").unwrap();
        let locked = dir.join("locked.keynn");
        std::fs::write(&locked, encrypted).unwrap();

        assert!(DeckDocument::is_encrypted(&locked));
        let missing = match DeckDocument::open(&locked, None, &FontSettings::default()) {
            Ok(_) => panic!("加密包不该在没有密码时打开"),
            Err(error) => error,
        };
        assert!(missing.contains("密码"), "{missing}");
        let wrong =
            match DeckDocument::open(&locked, Some("wrong-password".into()), &FontSettings::default()) {
            Ok(_) => panic!("错误密码不该打开"),
            Err(error) => error,
        };
        assert!(!wrong.is_empty());
        let opened =
            DeckDocument::open(&locked, Some(password.into()), &FontSettings::default()).unwrap();
        assert_eq!(opened.info.pages.len(), 1);

        std::fs::remove_dir_all(&dir).ok();
    }
}
