//! 幻术播放器：独立应用，只读 PDF 与 `.keynn`。
//!
//! 主题只换**播放器外壳**（舞台底纹、控制条、胶片条），PDF 的幻灯片内容不跟着变
//! —— 它是烘焙好的画面；`.keynn` 是源数据，换主题会重新渲染幻灯片。
//!
//! 复用编辑器 crate 的主题 token、控件、图标与平台层（文件对话框、全屏、退出语义），
//! 但**不碰数据库**：设置存在 `<data_dir>/player.json`。

pub mod keynn;
pub mod presentation;
pub mod settings;
pub mod source;

use std::path::PathBuf;
use std::time::Instant;

use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, point, px, size, AnyElement, App, Bounds, Context, Entity, ExternalPaths, FocusHandle,
    Render, SharedString, TitlebarOptions, WeakEntity, Window, WindowBounds,
};

use crate::player::presentation::Presentation;
use crate::player::settings::{Settings, StretchMode};
use crate::player::source::Source;
use crate::password_dialog::{PasswordDialog, PasswordMode};
use crate::theme::StudioExt as _;
use crate::widgets;
use crate::{icons, platform, theme};

/// 进程入口（`src/bin/player.rs` 只调它）。
pub fn run() {
    let cli = Cli::parse();
    if cli.help {
        Cli::print_help();
        return;
    }
    let started = Instant::now();
    gpui_kit::application()
        .with_assets(icons::NativeAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            platform::init(cx);
            #[cfg(target_os = "linux")]
            cx.set_app_identity("huanshu-player", "幻述播放器");
            theme::init_typography(cx);

            let mut settings = Settings::load();
            settings.prune_recent();
            if let Some(stretch) = cli.stretch {
                settings.stretch = stretch;
            }
            let theme_id = cli.theme.clone().unwrap_or_else(|| settings.theme.clone());
            settings.theme = theme_id.clone();
            // 播放器不跟随系统主题：现场要的是「我选的那套」，不是桌面环境的那套。
            theme::set_follow_system(false, cx);
            let fonts = huanshu_core::state::load_bootstrap_settings()
                .map(|settings| settings.fonts)
                .unwrap_or_default();
            theme::apply(&theme_id, Some(&fonts), None, cx);

            let mut options = gpui_kit::component::TitleBar::window_options();
            options.titlebar = Some(TitlebarOptions {
                title: Some("幻述播放器".into()),
                traffic_light_position: Some(point(px(12.0), px(12.0))),
                ..gpui_kit::component::TitleBar::title_bar_options()
            });
            options.window_min_size = Some(size(px(720.), px(480.)));
            #[cfg(target_os = "linux")]
            {
                options.app_id = Some("huanshu-player".into());
            }
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.), px(800.)),
                cx,
            )));

            let path = cli.path.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                let player = cx.new(|cx| Player::new(settings, fonts, window, cx));
                if let Some(path) = path.clone() {
                    let handle = player.clone();
                    window.defer(cx, move |window, cx| {
                        handle.update(cx, |player, cx| {
                            player.open(path, window, cx);
                            eprintln!(
                                "[player] 打开到首帧 {:.0} ms",
                                started.elapsed().as_secs_f64() * 1000.0
                            );
                        });
                    });
                }
                player
            })
            .expect("open the player window");
        });
}

/// 命令行参数。
#[derive(Debug, Default)]
struct Cli {
    path: Option<PathBuf>,
    theme: Option<String>,
    stretch: Option<StretchMode>,
    help: bool,
}

impl Cli {
    fn parse() -> Self {
        let mut cli = Cli::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => cli.help = true,
                "--theme" => cli.theme = args.next(),
                "--stretch" => {
                    cli.stretch = args.next().and_then(|value| match value.as_str() {
                        "contain" | "等比" => Some(StretchMode::Contain),
                        "fill" | "拉伸" => Some(StretchMode::Fill),
                        "cover" | "裁切" => Some(StretchMode::Cover),
                        "pad" | "补边" => Some(StretchMode::Pad),
                        other => {
                            eprintln!("[player] 不认识的 --stretch {other}，忽略");
                            None
                        }
                    })
                }
                other if other.starts_with('-') => {
                    eprintln!("[player] 不认识参数 {other}，忽略");
                }
                other => cli.path = Some(PathBuf::from(other)),
            }
        }
        cli
    }

    fn print_help() {
        println!(
            "幻术播放器 {}\n\n用法：huanshu-player [文件] [--theme <id>] [--stretch <contain|fill|cover|pad>]\n\n  文件        PDF 或 .keynn；不传就打开文件对话框\n  --theme     外壳主题：dark-yellow / dark-blue / dark-terminal / light-terminal /\n              light-editorial / light-notes\n  --stretch   默认铺法，也可在播放时按 S 切换",
            env!("CARGO_PKG_VERSION")
        );
    }
}

/// 播放器根视图：首页（打开 / 最近）+ 正在播放的演示。
pub struct Player {
    settings: Settings,
    fonts: huanshu_core::types::FontSettings,
    presentation: Option<Entity<Presentation>>,
    /// 打开失败时显示在首页上的一句话。
    error: Option<String>,
    focus: FocusHandle,
}

impl Player {
    pub fn new(
        settings: Settings,
        fonts: huanshu_core::types::FontSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            settings,
            fonts,
            presentation: None,
            error: None,
            focus,
        }
    }

    /// 打开一个 PDF / `.keynn` 并立刻播放。加密包先问密码。
    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if crate::player::keynn::DeckDocument::is_encrypted(&path) {
            self.prompt_password(path, None, window, cx);
            return;
        }
        self.open_with(path, None, window, cx);
    }

    fn open_with(
        &mut self,
        path: PathBuf,
        password: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match Source::open(&path, password.clone()) {
            Ok(source) => {
                let weak: WeakEntity<Player> = cx.weak_entity();
                let settings = self.settings.clone();
                let entity = cx.new(|cx| Presentation::new(source, settings, weak, window, cx));
                entity.update(cx, |presentation, cx| presentation.focus(window, cx));
                self.presentation = Some(entity);
                self.settings.push_recent(&path);
                self.settings.save();
                self.error = None;
            }
            Err(error) => {
                if password.is_some() {
                    // 密码错了：回到密码框，把原因写在框里（不往首页丢一条看不懂的错误）。
                    self.prompt_password(path, Some(error), window, cx);
                } else {
                    eprintln!("[player] 打开失败：{error}");
                    self.error = Some(error);
                }
            }
        }
        cx.notify();
    }

    /// 加密的 `.keynn` 密码框。`error` 非空时显示在上一次输入的下方。
    fn prompt_password(
        &mut self,
        path: PathBuf,
        error: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let weak = cx.weak_entity();
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_string);
        PasswordDialog::open(window, cx, move |window, cx| {
            let weak = weak.clone();
            let path = path.clone();
            let name = name.clone();
            let error = error.clone();
            let mut dialog = PasswordDialog::new(
                PasswordMode::Decrypt,
                name,
                move |password, window, cx| {
                    let Some(player) = weak.upgrade() else {
                        return;
                    };
                    player.update(cx, |player, cx| {
                        window.close_dialog(cx);
                        player.open_with(path.clone(), Some(password), window, cx);
                    });
                },
                |_window, _cx| {},
                window,
                cx,
            );
            if let Some(error) = error {
                dialog.set_external_error(error, cx);
            }
            dialog
        });
    }

    pub fn close_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(presentation) = self.presentation.take() {
            presentation.update(cx, |presentation, cx| presentation.release(window, cx));
        }
        if window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        self.focus_window(window, cx);
        cx.notify();
    }

    /// 切换外壳主题。`.keynn` 顺带重渲（它是源数据），PDF 只换外壳。
    pub fn set_theme(&mut self, theme_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        theme::apply(theme_id, Some(&self.fonts), Some(window), cx);
        self.settings.theme = theme_id.to_string();
        self.settings.save();
        if let Some(presentation) = self.presentation.clone() {
            let id = theme_id.to_string();
            presentation.update(cx, |presentation, cx| presentation.on_theme(&id, window, cx));
        }
        cx.refresh_windows();
        cx.notify();
    }

    fn focus_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        platform::pick_paths(
            self,
            platform::Pick::File(platform::SLIDES),
            window,
            cx,
            |this, paths, window, cx| {
                if let Some(path) = paths.into_iter().next() {
                    this.open(path, window, cx);
                }
            },
        );
    }

    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.studio().colors;
        let mut recent: Vec<PathBuf> = self.settings.recent.clone();
        recent.retain(|path| path.exists());
        let has_recent = !recent.is_empty();

        let open_weak = cx.weak_entity();
        let card = div()
            .w(px(680.0))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(28.0))
            .rounded(px(14.0))
            .bg(c.panel)
            .border_1()
            .border_color(c.border)
            .shadow(crate::theme::presentation::page_shadow(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(widgets::brand_mark(34.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(20.0)).child("幻述播放器"))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.muted)
                                    .child("播放 PDF 与 .keynn 幻灯片"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        widgets::primary_button("player-open", "打开文件…").on_click(
                            cx.listener(|this, _event, window, cx| this.open_dialog(window, cx)),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.muted)
                            .child("也可以把文件拖进窗口，或用磁盘上的文件直接启动本程序"),
                    ),
            )
            .when_some(self.error.clone(), |card, error| {
                card.child(
                    div()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(c.error_bg)
                        .border_1()
                        .border_color(c.error_border)
                        .text_size(px(12.0))
                        .text_color(c.error)
                        .child(error),
                )
            })
            .child(div().text_size(px(12.0)).text_color(c.muted).child("最近打开"))
            .when(!has_recent, |card| {
                card.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c.muted)
                        .child("还没有打开过文件。双击 PDF 或 .keynn 就能开始。"),
                )
            })
            .children(recent.into_iter().map(|path| {
                let name = path
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("未命名")
                    .to_string();
                let parent = path
                    .parent()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_default();
                let weak = open_weak.clone();
                let target = path.clone();
                div()
                    .id(SharedString::from(path.display().to_string()))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.surface)
                    .cursor_pointer()
                    .hover(|style| style.border_color(c.border_hover))
                    .child(div().text_size(px(13.0)).child(name))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c.muted)
                            .truncate()
                            .child(parent),
                    )
                    .on_click(move |_event, window, cx| {
                        if let Some(player) = weak.upgrade() {
                            let path = target.clone();
                            player.update(cx, |player, cx| player.open(path, window, cx));
                        }
                    })
            }));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .child(widgets::title_bar(None, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(24.0))
                    .child(card),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                let Some(path) = paths.paths().iter().find(|path| is_slide_file(path)).cloned()
                else {
                    return;
                };
                this.open(path, window, cx);
            }))
            .into_any_element()
    }
}

/// 播放器认得的扩展名（与 [`platform::SLIDES`] 的过滤器一致）。
fn is_slide_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf") || ext.eq_ignore_ascii_case("keynn"))
}

impl Render for Player {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(presentation) = self.presentation.clone() {
            return div().size_full().child(presentation).into_any_element();
        }
        self.home(window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pdf_and_keynn_are_accepted() {
        assert!(is_slide_file(std::path::Path::new("a.pdf")));
        assert!(is_slide_file(std::path::Path::new("a.KEYNN")));
        assert!(!is_slide_file(std::path::Path::new("a.md")));
        assert!(!is_slide_file(std::path::Path::new("a")));
    }
}
