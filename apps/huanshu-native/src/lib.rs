//! 幻述原生界面（GPUI Kit）：逐页复刻 Tauri + Vue 版。
//!
//! 结构见 `README.md`「框架」一节与 `docs/native/parity.md`（逐项功能对照）。
//! 业务逻辑全在 `huanshu_core`；本工程只做界面。
//!
//! 本 crate 现在是 **lib + 两个 bin**：
//! - `src/main.rs`（`huanshu-native`）：编辑器与生成流水线；
//! - `src/bin/player.rs`（`huanshu-player`）：独立播放器，只读 PDF 与 `.keynn`。
//!
//! 播放器复用这里的主题、控件、图标、平台层（文件对话框、全屏、退出语义），
//! 自己的代码全在 [`player`] 一个模块里。

pub mod app;
pub mod cli;
pub mod export;
pub mod formulas;
pub mod generation;
pub mod icons;
pub mod images;
pub mod pages;
pub mod password_dialog;
pub mod platform;
pub mod player;
pub mod present;
pub mod router;
pub mod shell;
pub mod slides;
pub mod tasks;
pub mod theme;
pub mod widgets;

use gpui_kit::prelude::*;
use gpui_kit::{point, px, size, App, Bounds, TitlebarOptions, WindowBounds};

/// 进程入口时刻，用来报冷启动到首帧。
static PROCESS_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// 编辑器的进程入口（`src/main.rs` 只调它）。
pub fn run() {
    let _ = PROCESS_START.set(std::time::Instant::now());
    let cli = cli::Cli::parse();

    // `--export-pdf` / `--export-typst` 是纯脚本路径：不建窗口，导完按退出码结束。
    if let (Some(project_id), Some(path)) = (cli.open, cli.export_pdf.clone()) {
        std::process::exit(export_only(project_id, path, cli.theme.as_deref()));
    }
    if let (Some(project_id), Some(path)) = (cli.open, cli.export_typst.clone()) {
        std::process::exit(export_typst_only(project_id, path, cli.theme.as_deref()));
    }

    gpui_kit::application()
        .with_assets(icons::NativeAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            // 退出、菜单栏、⌘Q（macOS）；关掉最后一个窗口即退出（全平台）。
            platform::init(cx);
            // Linux：给应用一个身份（Wayland 的 app id / 通知里的应用名），
            // 桌面环境才能把窗口和 .desktop 文件对上（任务栏图标、窗口分组）。
            #[cfg(target_os = "linux")]
            cx.set_app_identity("huanshu-native", "幻述");
            theme::init_typography(cx);
            let (shared, current, _data_dir) = app::load();
            let theme_id = match cli.theme.as_deref() {
                Some(requested) => {
                    match huanshu_core::services::settings::set_app_theme(&shared, requested) {
                        Ok(()) => requested.to_string(),
                        Err(error) => {
                            eprintln!("[native] --theme {requested}: {error}");
                            current.id.to_string()
                        }
                    }
                }
                None => current.id.to_string(),
            };
            let font = shell::font_settings(&shared);
            // 外壳配色是否跟随 Omarchy 系统主题（默认开启；非 Omarchy 时读不到系统主题，
            // 自动退回内置配色）。必须在 `theme::apply` 之前写进全局量。
            let follow_system = huanshu_core::services::settings::get_follow_system_theme(&shared)
                .unwrap_or(cfg!(target_os = "linux"));
            theme::set_follow_system(follow_system, cx);
            theme::apply(&theme_id, Some(&font), None, cx);
            // 系统主题变了就把外壳重新配色（轮询，见 `theme::watch_system_theme`）。
            theme::watch_system_theme(cx);

            // 预热渲染器：扫描系统字体约 0.5 秒，不该由第一张图来付。
            cx.background_spawn(async move {
                huanshu_core::services::export::renderer();
            })
            .detach();

            if let Some(seconds) = cli.quit_after {
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(seconds))
                        .await;
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }

            let mut options = gpui_kit::component::TitleBar::window_options();
            options.titlebar = Some(TitlebarOptions {
                title: Some("幻述".into()),
                traffic_light_position: Some(point(px(12.0), px(12.0))),
                ..gpui_kit::component::TitleBar::title_bar_options()
            });
            options.window_min_size = Some(size(px(1080.), px(680.)));
            #[cfg(target_os = "linux")]
            {
                options.app_id = Some("huanshu-native".into());
            }
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1440.), px(900.)),
                cx,
            )));
            let route = cli.route.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(move |cx| shell::Shell::new(shared, route, window, cx))
            })
            .expect("open the native window");
        });
}

/// 冷启动到首页出现的耗时，release 构建下由 `tools/coldstart.ps1` 解析这一行。
pub fn note_first_frame() {
    if let Some(start) = PROCESS_START.get() {
        eprintln!(
            "[coldstart] first-frame {:.1} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}

/// 没有窗口的 Typst 工程导出：只打印一行摘要，退出码 0/1。
fn export_typst_only(project_id: i64, path: std::path::PathBuf, theme: Option<&str>) -> i32 {
    let (shared, current, _) = app::load();
    let theme = theme.unwrap_or(current.id).to_string();
    match app::export_typst_project(&shared, project_id, None, path, theme) {
        Ok(report) => {
            eprintln!("[export] {}", export::summarize_project(&report));
            0
        }
        Err(error) => {
            eprintln!("[export] 失败：{error}");
            1
        }
    }
}

/// 没有窗口的导出：只打印一行摘要，退出码 0/1。
fn export_only(project_id: i64, path: std::path::PathBuf, theme: Option<&str>) -> i32 {
    let (shared, current, _) = app::load();
    let theme = theme.unwrap_or(current.id).to_string();
    match app::export_pdf(&shared, project_id, None, path, theme) {
        Ok(report) => {
            eprintln!("[export] {}", export::summarize(&report));
            0
        }
        Err(error) => {
            eprintln!("[export] 失败：{error}");
            1
        }
    }
}
