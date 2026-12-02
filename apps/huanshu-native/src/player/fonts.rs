//! 播放器的字体设置：`.keynn` 是源数据，播放时必须用播放器自己的字体设置，
//! 否则同一份工程包在不同机器上会按本机默认字体重排。
//!
//! 字体选择弹层复用编辑器「外观与字体」里的 [`FontPicker`]；这里只负责角色列表、
//! 系统字体枚举与预览。PDF 是成品画面，字体设置只影响 `.keynn` 与播放器外壳。

use gpui_kit::component::input::InputState;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, AnyElement, Context, FocusHandle, KeyDownEvent, SharedString, WeakEntity, Window,
};
use huanshu_core::fonts::SystemFont;
use huanshu_core::types::FontSettings;

use crate::icons::carbon;
use crate::pages::settings::appearance::{
    self, FontPicker, FontPickerHost, FontRole,
};
use crate::tasks::run_bg;
use crate::theme::StudioExt as _;
use crate::widgets;

use super::Player;

/// 播放器要暴露的字体角色。编辑器字体（Markdown 源码）与播放无关，不显示。
const ROLES: [FontRole; 9] = [
    FontRole::Interface,
    FontRole::Title,
    FontRole::Subtitle,
    FontRole::Body,
    FontRole::Caption,
    FontRole::Number,
    FontRole::Code,
    FontRole::Math,
    FontRole::Fallback,
];

pub struct FontSettingsView {
    fonts: FontSettings,
    fonts_list: Option<Vec<SystemFont>>,
    fonts_error: Option<String>,
    player: WeakEntity<Player>,
    focus: FocusHandle,
}

impl FontSettingsView {
    pub fn new(
        fonts: FontSettings,
        player: WeakEntity<Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut fonts = fonts;
        fonts.normalize();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut this = Self {
            fonts,
            fonts_list: None,
            fonts_error: None,
            player,
            focus,
        };
        this.load_fonts(window, cx);
        this
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn load_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fonts_list.is_some() {
            return;
        }
        run_bg(
            window,
            cx,
            huanshu_core::fonts::enumerate_system_fonts,
            |this: &mut Self, result, _window, cx| {
                match result {
                    Ok(fonts) if !fonts.is_empty() => {
                        this.fonts_list = Some(fonts);
                        this.fonts_error = None;
                    }
                    Ok(_) => {
                        this.fonts_error = Some("没有读取到可用字体。".to_string());
                    }
                    Err(error) => this.fonts_error = Some(error),
                }
                cx.notify();
            },
        );
    }

    fn open_picker(
        &mut self,
        role: FontRole,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = cx.weak_entity();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索中文或英文名称"));
        let current = role.get(&self.fonts).to_string();
        let fonts = self.fonts_list.clone().unwrap_or_default();
        let loaded = self.fonts_list.is_some();
        let error = self.fonts_error.clone();
        let picker = cx.new(|cx| {
            FontPicker::new(role, current, fonts, loaded, error, page, search.clone(), cx)
        });
        window.open_dialog(cx, move |dialog, _window, _cx| {
            dialog
                .overlay(true)
                .close_button(false)
                .w(px(760.0))
                .child(picker.clone())
        });
        search.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fonts = FontSettings::default();
        self.fonts.normalize();
        self.publish(window, cx);
        cx.notify();
    }

    fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(player) = self.player.upgrade() {
            let fonts = self.fonts.clone();
            player.update(cx, |player, cx| player.apply_fonts(fonts, window, cx));
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(player) = self.player.upgrade() {
            player.update(cx, |player, cx| player.close_font_settings(window, cx));
        }
    }

    fn row(&self, role: FontRole, loaded: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.studio().colors;
        let value = role.get(&self.fonts).to_string();
        let label = appearance::trigger_label(
            self.fonts_list.as_deref().unwrap_or_default(),
            &value,
            loaded,
        );
        let missing = loaded
            && appearance::find_system_font(
                self.fonts_list.as_deref().unwrap_or_default(),
                &value,
            )
            .is_none();
        div()
            .id(SharedString::from(format!("player-font-row-{}", role.key())))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(16.0))
            .px(px(14.0))
            .py(px(11.0))
            .rounded(widgets::radius(cx, 8.0))
            .hover(|style| style.bg(c.surface))
            .child(
                div()
                    .w(px(170.0))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(13.0)).child(role.label()))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.muted)
                            .child(role.desc()),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "player-font-trigger-{}",
                                role.key()
                            )))
                            .w(px(250.0))
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(widgets::radius(cx, 8.0))
                            .bg(c.panel)
                            .border_1()
                            .border_color(c.border)
                            .cursor_pointer()
                            .hover(|style| style.border_color(c.primary_border))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.0))
                                    .truncate()
                                    .child(label),
                            )
                            .child(carbon("chevron-down"))
                            .on_click(cx.listener(move |this, _event, window, cx| {
                                this.open_picker(role, window, cx)
                            })),
                    )
                    .when(missing, |col| {
                        col.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c.primary)
                                .child(format!(
                                    "此字体未安装，已回退到{}。",
                                    crate::platform::DEFAULT_FONT_LABEL
                                )),
                        )
                    }),
            )
            .into_any_element()
    }

    fn preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.studio().colors;
        let font = |role: FontRole| SharedString::from(role.get(&self.fonts).to_string());
        widgets::panel(cx)
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.muted)
                            .font_family(font(FontRole::Number))
                            .child("01"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.muted)
                            .child("预览"),
                    ),
            )
            .child(
                div()
                    .text_size(px(24.0))
                    .font_family(font(FontRole::Title))
                    .child("让想法清晰呈现"),
            )
            .child(
                div()
                    .text_size(px(15.0))
                    .font_family(font(FontRole::Subtitle))
                    .child("从灵感到表达 · Ideas into Stories"),
            )
            .child(div().h(px(1.0)).w_full().bg(c.border))
            .child(
                div()
                    .text_size(px(13.0))
                    .font_family(font(FontRole::Body))
                    .child("将 Markdown 文档转化为精美演示文稿。"),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(c.muted)
                    .font_family(font(FontRole::Caption))
                    .child("资料来源 · 重点提示 · 2026"),
            )
            .into_any_element()
    }
}

impl FontPickerHost for FontSettingsView {
    fn font_picker_selected(
        &mut self,
        role: FontRole,
        name: &str,
        apply_all: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        appearance::set_font(&mut self.fonts, role, name, apply_all);
        self.fonts.normalize();
        self.publish(window, cx);
        cx.notify();
    }

    fn font_picker_fonts_loaded(&mut self, fonts: Vec<SystemFont>, cx: &mut Context<Self>) {
        self.fonts_list = Some(fonts);
        self.fonts_error = None;
        cx.notify();
    }
}

impl Render for FontSettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = cx.studio().colors;
        let title = if window.is_fullscreen() {
            None
        } else {
            Some(widgets::title_bar(None, window, cx))
        };
        let loaded = self.fonts_list.is_some();
        let status = if let Some(error) = &self.fonts_error {
            error.clone()
        } else if loaded {
            format!(
                "已安装 {} 种字体",
                self.fonts_list.as_ref().map_or(0, Vec::len)
            )
        } else {
            "正在读取系统字体…".to_string()
        };

        let rows = ROLES
            .iter()
            .map(|role| self.row(*role, loaded, cx))
            .collect::<Vec<_>>();

        div()
            .id("player-font-settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key.as_str() == "escape" {
                    this.close(window, cx);
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(c.bg)
            .when_some(title, |root, title| root.child(title))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(28.0))
                    .py(px(18.0))
                    .border_b_1()
                    .border_color(c.border)
                    .child(
                        widgets::ghost_button("player-fonts-back", "返回")
                            .icon(carbon("arrow-left"))
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.close(window, cx)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(18.0)).child("字体设置"))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.muted)
                                    .child("用于播放 .keynn；PDF 已是成品画面，内容不受影响"),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        widgets::ghost_button("player-fonts-reset", "恢复默认")
                            .icon(carbon("reset"))
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.reset(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("player-fonts-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(28.0))
                    .child(
                        div()
                            .w(px(900.0))
                            .max_w_full()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(c.muted)
                                            .child(status),
                                    )
                                    .when(self.fonts_error.is_some(), |row| {
                                        row.child(
                                            widgets::ghost_button(
                                                "player-fonts-retry",
                                                "重试",
                                            )
                                            .icon(carbon("reset"))
                                            .on_click(cx.listener(
                                                |this, _event, window, cx| {
                                                    this.fonts_error = None;
                                                    this.load_fonts(window, cx);
                                                    cx.notify();
                                                },
                                            )),
                                        )
                                    }),
                            )
                            .child(
                                widgets::panel(cx)
                                    .p(px(10.0))
                                    .flex()
                                    .flex_col()
                                    .children(rows),
                            )
                            .child(self.preview(cx))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.muted)
                                    .child(
                                        "修改会立即保存到 player.json，并重新渲染正在播放的 .keynn。",
                                    ),
                            ),
                    ),
            )
    }
}
