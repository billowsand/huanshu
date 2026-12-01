//! 播放器的主视图：舞台、翻页、控制条、全屏与四种铺法。
//!
//! 与编辑器里的演示（`present.rs`）是同一套交互（←→/空格/Home/End/F/S/Esc、点舞台翻页、
//! 触摸滑动、胶片条、主题圆点），差别在画面来源：这里不读牌组，只问 [`Source`] 要一页的像素。
//!
//! 三种铺法对应三种光栅化策略：
//! - 等比 / 补边：按能放下的尺寸出图，1:1 显示；
//! - 拉伸铺满：PDF 直接按舞台像素网格各向异性出图（字不糊），`.keynn` 按宽度出图后贴满；
//! - 裁切铺满：按铺满的比例出图，再居中裁到舞台尺寸。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    div, img, px, Animation, AnimationExt as _, AnyElement, App, Context, FocusHandle, KeyDownEvent,
    MouseButton, ObjectFit, RenderImage, ScrollDelta, ScrollWheelEvent, SharedString, TouchPhase,
    WeakEntity, Window,
};

use crate::icons::carbon;
use crate::images::drop_all;
use crate::player::settings::{Settings, StretchMode};
use crate::player::source::{
    Crop, DocumentInfo, PageInfo, RasterRequest, Reply, Source, SourceKind,
};
use crate::player::Player;
use crate::theme::presentation::{backdrop, page_shadow};
use crate::theme::StudioExt as _;
use crate::widgets;

/// 后面预取几页 / 前面几页。
const PREFETCH_AHEAD: usize = 3;
const PREFETCH_BEHIND: usize = 1;
/// 缓存里最多留几张全尺寸图。4K 一页约 33 MB，别照着编辑器的 10 张抄。
const MAX_CACHED: usize = 5;
const CONTROLS_H: f32 = 56.0;
const SHORTCUT_HINT: Duration = Duration::from_secs(4);
const SWIPE_MIN: f32 = 50.0;
const CONTROLS_FADE: Duration = Duration::from_millis(300);
const CONTROLS_LIFT: f32 = 8.0;
const CONTROLS_BG_ALPHA: f32 = 0.72;
const CONTROLS_BORDER_ALPHA: f32 = 0.45;
/// 光栅宽度档位：窗口拖动时不要每 1px 都重渲。
const RASTER_BUCKET: u32 = 64;
/// 一页光栅的像素上限（约 4K）：4K 一页 RGBA 正好 33 MB，再大就得在内存和清晰度之间选内存。
const MAX_RASTER_PIXELS: f32 = 8_300_000.0;
/// 指针离舞台左右边缘多近才显示翻页箭头（逻辑像素）。
const EDGE_ZONE_W: f32 = 96.0;
/// 命中区高度：只有箭头上下这一段，避免整条边都变成「上一页」。
const EDGE_ZONE_H: f32 = 120.0;

pub struct Presentation {
    source: Source,
    info: DocumentInfo,
    index: usize,
    stretch: StretchMode,
    settings: Settings,
    cache: HashMap<Key, Arc<RenderImage>>,
    /// 页码 → 在途请求（键 + 请求号）。
    inflight: HashMap<usize, (Key, u64)>,
    failed: HashMap<usize, String>,
    last_used: HashMap<usize, u64>,
    tick: u64,
    /// 舞台尺寸 / 铺法的指纹：变了就换代（见 [`Presentation::pump`]）。
    fingerprint: Option<(StretchMode, i32, i32, u32)>,
    /// 当前「代」：带旧代号的请求在后台直接丢。
    generation: u64,
    /// 已经不用、等下一帧交还 GPUI 图集的图。
    to_drop: Vec<Arc<RenderImage>>,
    focus: FocusHandle,
    player: WeakEntity<Player>,
    opened_at: Instant,
    controls_hovered: bool,
    /// 指针是否贴在舞台左右边缘：翻页箭头只在贴边时出现，平时不压在幻灯片上。
    edge_left: bool,
    edge_right: bool,
    swipe: Swipe,
    did_swipe: bool,
}

/// 一页图的身份：页码 + 出图尺寸 + 裁切位置。任何一个变了就得重渲。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key {
    pub page: usize,
    pub width: u32,
    pub height: u32,
    pub crop_x: u32,
    pub crop_y: u32,
}

/// 一帧的舞台几何：显示多大、出多少像素、要不要裁。
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub disp_w: f32,
    pub disp_h: f32,
    pub key: Key,
    pub request: RasterRequest,
}

/// 纯函数，单测直接盯它。
pub fn plan_for(
    page: PageInfo,
    kind: SourceKind,
    stretch: StretchMode,
    avail: (f32, f32),
    scale: f32,
) -> Plan {
    let (pw, ph) = (page.width.max(1.0), page.height.max(1.0));
    let aspect = ph / pw;
    let (aw, ah) = (avail.0.max(1.0), avail.1.max(1.0));

    // 显示框（逻辑像素）。
    let (disp_w, disp_h) = match stretch {
        StretchMode::Contain | StretchMode::Pad => {
            let mut width = aw;
            let mut height = width * aspect;
            if height > ah {
                height = ah;
                width = height / aspect;
            }
            (width, height)
        }
        // 拉伸与裁切都铺满舞台；区别在出图（裁切按盖住的比例出，再切）。
        StretchMode::Fill | StretchMode::Cover => (aw, ah),
    };

    // 出图尺寸（逻辑像素）。
    let (render_w, render_h) = match (stretch, kind.anisotropic()) {
        // 只能等比出图：按较宽的一边来，显示时贴满。
        (_, false) => {
            let width = (disp_w * scale).max(disp_h * scale / aspect);
            (width / scale, width / scale * aspect)
        }
        // 裁切：按盖住舞台的比例出图。
        (StretchMode::Cover, true) => {
            let mut width = aw;
            let mut height = width * aspect;
            if height < ah {
                height = ah;
                width = height / aspect;
            }
            (width, height)
        }
        _ => (disp_w, disp_h),
    };

    let mut raster_w = bucket(render_w * scale);
    let mut raster_h = ((raster_w as f32) * (render_h / render_w)).round().max(1.0) as u32;

    // 像素预算：一页最多约 8.3 MP（4K）。超了按比例缩，宁可略软也别一次吃掉上百 MB。
    //
    // 裁切铺满要分开算：PDF 只渲染**裁切框**那一块（整页网格是虚拟的，不分配内存），
    // 所以预算应该管裁切框；`.keynn` 是整页出图后再裁，预算管整页。
    let mut crop = None;
    if stretch == StretchMode::Cover {
        let mut target_w = (disp_w * scale).round().max(1.0);
        let mut target_h = (disp_h * scale).round().max(1.0);
        if kind.anisotropic() {
            let pixels = target_w * target_h;
            if pixels > MAX_RASTER_PIXELS {
                let shrink = (MAX_RASTER_PIXELS / pixels).sqrt();
                target_w = (target_w * shrink).round().max(1.0);
                target_h = (target_h * shrink).round().max(1.0);
            }
        } else {
            let pixels = raster_w as f32 * raster_h as f32;
            if pixels > MAX_RASTER_PIXELS {
                let shrink = (MAX_RASTER_PIXELS / pixels).sqrt();
                raster_w = ((raster_w as f32 * shrink).round() as u32).max(1);
                raster_h = ((raster_h as f32 * shrink).round() as u32).max(1);
                target_w = (target_w * shrink).round().max(1.0);
                target_h = (target_h * shrink).round().max(1.0);
            }
        }
        let (target_w, target_h) = (target_w as u32, target_h as u32);
        let x = raster_w.saturating_sub(target_w) / 2;
        let y = raster_h.saturating_sub(target_h) / 2;
        crop = Some(Crop {
            x,
            y,
            width: target_w.min(raster_w),
            height: target_h.min(raster_h),
        });
    } else {
        // 出图尺寸就是分配尺寸（PDF 与 `.keynn` 都一样）：超预算要降，8K 屏也吃不满内存。
        let pixels = raster_w as f32 * raster_h as f32;
        if pixels > MAX_RASTER_PIXELS {
            let shrink = (MAX_RASTER_PIXELS / pixels).sqrt();
            raster_w = ((raster_w as f32 * shrink).round() as u32).max(1);
            raster_h = ((raster_h as f32 * shrink).round() as u32).max(1);
        }
    }

    Plan {
        disp_w,
        disp_h,
        key: Key {
            page: usize::MAX, // 调用方填
            width: raster_w,
            height: raster_h,
            crop_x: crop.map_or(0, |crop| crop.x),
            crop_y: crop.map_or(0, |crop| crop.y),
        },
        request: RasterRequest {
            page: usize::MAX,
            width: raster_w,
            height: raster_h,
            crop,
        },
    }
}

fn bucket(width: f32) -> u32 {
    let width = width.max(1.0).round() as u32;
    width.div_ceil(RASTER_BUCKET) * RASTER_BUCKET
}

/// 一次触摸滑动的手势状态（与编辑器里的演示同一套判定）。
#[derive(Default)]
struct Swipe {
    active: bool,
    dx: f32,
    dy: f32,
}

impl Swipe {
    fn push(&mut self, phase: TouchPhase, delta: (f32, f32)) {
        match phase {
            TouchPhase::Started => {
                *self = Swipe {
                    active: true,
                    dx: delta.0,
                    dy: delta.1,
                }
            }
            TouchPhase::Moved if self.active => {
                self.dx += delta.0;
                self.dy += delta.1;
            }
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {}
        }
    }

    fn take(&mut self) -> Option<isize> {
        let swipe = std::mem::take(self);
        if !swipe.active || swipe.dx.abs() <= swipe.dy.abs() || swipe.dx.abs() <= SWIPE_MIN {
            return None;
        }
        Some(if swipe.dx < 0.0 { 1 } else { -1 })
    }
}

impl Presentation {
    pub fn new(
        mut source: Source,
        settings: Settings,
        player: WeakEntity<Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        source.set_theme(&settings.theme);
        let info = source.info.clone();
        let stretch = settings.stretch;
        let mut replies = source.take_replies().expect("replies are taken once");
        cx.spawn(async move |this, cx| {
            while let Some(reply) = replies.next().await {
                if this
                    .update(cx, |view, cx| view.on_reply(reply, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        if !window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        Self {
            source,
            info,
            index: 0,
            stretch,
            settings,
            cache: HashMap::new(),
            inflight: HashMap::new(),
            failed: HashMap::new(),
            last_used: HashMap::new(),
            tick: 0,
            fingerprint: None,
            generation: 0,
            to_drop: Vec::new(),
            focus: cx.focus_handle(),
            player,
            opened_at: Instant::now(),
            controls_hovered: false,
            edge_left: false,
            edge_right: false,
            swipe: Swipe::default(),
            did_swipe: false,
        }
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    pub fn title(&self) -> &str {
        &self.info.title
    }

    /// 交还全部位图（窗口关闭或被换掉时调用）。
    pub fn release(&mut self, window: &mut Window, cx: &mut App) {
        let images: Vec<Arc<RenderImage>> = self.cache.drain().map(|(_, image)| image).collect();
        drop_all(images, Some(window), cx);
    }

    /// 主题变了：`.keynn` 要重渲（它是源数据），PDF 不用（画面已经烘焙好）。
    pub fn on_theme(&mut self, theme: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = theme.to_string();
        if self.info.kind != SourceKind::Deck {
            return;
        }
        self.source.set_theme(theme);
        let images: Vec<Arc<RenderImage>> = self.cache.drain().map(|(_, image)| image).collect();
        drop_all(images, Some(window), cx);
        self.inflight.clear();
        self.failed.clear();
        cx.notify();
    }

    fn go(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.info.pages.len() && index != self.index {
            self.index = index;
            self.did_swipe = false;
            cx.notify();
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = self.index as isize + delta;
        if next >= 0 {
            self.go(next as usize, cx);
        }
    }

    fn cycle_stretch(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.stretch = if forward {
            self.stretch.next()
        } else {
            self.stretch.prev()
        };
        self.settings.stretch = self.stretch;
        self.settings.save();
        // 出图尺寸变了：旧图全部作废（它们的键对不上，留着只会占内存）。
        // 不能直接丢：GPUI 不会自己回收图集，下一帧统一 `drop_image`。
        let images: Vec<Arc<RenderImage>> = self.cache.drain().map(|(_, image)| image).collect();
        self.to_drop.extend(images);
        self.inflight.clear();
        self.failed.clear();
        self.generation = self.source.begin_generation();
        cx.notify();
    }

    fn exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(player) = self.player.upgrade() {
            player.update(cx, |player, cx| player.close_presentation(window, cx));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shift = event.keystroke.modifiers.shift;
        match event.keystroke.key.as_str() {
            "right" | "down" | "space" | "pagedown" => self.step(1, cx),
            "left" | "up" | "pageup" | "backspace" => self.step(-1, cx),
            "home" => self.go(0, cx),
            "end" => self.go(self.info.pages.len().saturating_sub(1), cx),
            "f" => window.toggle_fullscreen(),
            "s" => self.cycle_stretch(!shift, cx),
            // 全屏时 Esc 先退全屏，再按才回到首页（与编辑器的演示一致）。
            "escape" if window.is_fullscreen() => window.toggle_fullscreen(),
            "escape" => self.exit(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn on_swipe(&mut self, event: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(delta) => (delta.x.as_f32(), delta.y.as_f32()),
            ScrollDelta::Lines(delta) => (delta.x, delta.y),
        };
        if event.touch_phase == TouchPhase::Started {
            self.did_swipe = false;
        }
        if matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            if let Some(steps) = self.swipe.take() {
                self.did_swipe = true;
                self.step(steps, cx);
            }
            return;
        }
        self.swipe.push(event.touch_phase, (dx, dy));
    }

    fn on_reply(&mut self, reply: Reply, cx: &mut Context<Self>) {
        match reply {
            Reply::Rendered(rendered) => {
                let Some((key, id)) = self.inflight.get(&rendered.page).copied() else {
                    return;
                };
                if id != rendered.request {
                    return;
                }
                self.inflight.remove(&rendered.page);
                let image =
                    crate::images::from_rgba(rendered.width, rendered.height, rendered.pixels);
                self.cache.insert(key, image);
                self.failed.remove(&rendered.page);
            }
            Reply::Failed {
                page,
                request,
                error,
            } => {
                let Some((_, id)) = self.inflight.get(&page).copied() else {
                    return;
                };
                if id != request {
                    return;
                }
                self.inflight.remove(&page);
                self.failed.insert(page, error);
            }
        }
        cx.notify();
    }

    /// 舞台可用区域（逻辑像素）。
    fn stage_area(&self, window: &Window) -> (f32, f32) {
        let size = window.viewport_size();
        let width = size.width.as_f32().max(1.0);
        let height = size.height.as_f32().max(1.0);
        if window.is_fullscreen() {
            (width, height)
        } else {
            ((width - 64.0).max(1.0), (height - 64.0).max(1.0))
        }
    }

    /// 当前页的计划。
    fn plan(&self, avail: (f32, f32), scale: f32) -> Plan {
        self.plan_for_page(self.index, avail, scale)
    }

    fn plan_for_page(&self, page: usize, avail: (f32, f32), scale: f32) -> Plan {
        let mut plan = plan_for(
            self.info.pages[page],
            self.info.kind,
            self.stretch,
            avail,
            scale,
        );
        plan.key.page = page;
        plan.request.page = page;
        plan
    }

    /// 发请求、预取、淘汰。每帧都能调：在途的页不会重复发。
    ///
    /// 三条纪律（都是实测踩出来的）：
    /// 1. 舞台尺寸 / 铺法一变就**换代**，后台把旧请求直接丢掉——否则队列里会排一串按旧尺寸
    ///    渲染的大图，当前页要等好几秒才轮到；
    /// 2. **当前页出图之前不预取**，预取会挤掉真正要看的那一页；
    /// 3. 淘汰的图不能直接 `drop`，要经 `drop_image` 交还 GPUI 图集。
    fn pump(&mut self, avail: (f32, f32), scale: f32, cx: &mut Context<Self>) {
        let fingerprint = (
            self.stretch,
            (avail.0.round() as i32) / 8,
            (avail.1.round() as i32) / 8,
            (scale * 100.0).round() as u32,
        );
        if self.fingerprint != Some(fingerprint) {
            self.fingerprint = Some(fingerprint);
            self.generation = self.source.begin_generation();
            self.inflight.clear();
            self.failed.clear();
        }

        let current = self.plan(avail, scale);
        let current_ready = self.cache.contains_key(&current.key);
        let mut wanted = vec![current.key];
        self.request_page(current);

        if current_ready {
            let total = self.info.pages.len();
            let from = self.index.saturating_sub(PREFETCH_BEHIND);
            let to = (self.index + PREFETCH_AHEAD).min(total.saturating_sub(1));
            let mut order: Vec<usize> = (from..=to).collect();
            order.sort_by_key(|page| page.abs_diff(self.index));
            for page in order {
                if page == self.index {
                    continue;
                }
                let plan = self.plan_for_page(page, avail, scale);
                wanted.push(plan.key);
                self.request_page(plan);
            }
        }

        // 当前页点名越频繁，越不容易被淘汰。
        self.tick += 1;
        self.last_used.insert(self.index, self.tick);
        for key in &wanted {
            self.last_used.insert(key.page, self.tick);
        }
        if self.cache.len() > MAX_CACHED {
            let mut evictable: Vec<(usize, u64)> = self
                .cache
                .keys()
                .filter(|key| !wanted.contains(key))
                .map(|key| (key.page, self.last_used.get(&key.page).copied().unwrap_or(0)))
                .collect();
            evictable.sort_by_key(|(_, used)| *used);
            let excess = self.cache.len() - MAX_CACHED;
            for (page, _) in evictable.into_iter().take(excess) {
                let keys: Vec<Key> = self
                    .cache
                    .keys()
                    .filter(|key| key.page == page)
                    .copied()
                    .collect();
                for key in keys {
                    if let Some(image) = self.cache.remove(&key) {
                        self.to_drop.push(image);
                    }
                }
            }
        }
        let _ = cx;
    }

    /// 排一页（已有图或在途就跳过）。
    fn request_page(&mut self, plan: Plan) {
        let page = plan.request.page;
        if self.cache.contains_key(&plan.key) || self.inflight.contains_key(&page) {
            return;
        }
        self.failed.remove(&page);
        if let Some(id) = self.source.request(plan.request, self.generation) {
            self.inflight.insert(page, (plan.key, id));
        }
    }
}

impl Render for Presentation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = cx.studio().colors;
        let theme_id = cx.studio().theme.id;
        let scale = window.scale_factor();
        let avail = self.stage_area(window);
        let plan = self.plan(avail, scale);
        self.pump(avail, scale, cx);

        // 交还上一帧淘汰的图。
        if !self.to_drop.is_empty() {
            let released = std::mem::take(&mut self.to_drop);
            drop_all(released, Some(window), cx);
        }

        let image = self.cache.get(&plan.key).cloned();
        let error = self.failed.get(&self.index).cloned();

        let stage: AnyElement = if let Some(image) = image {
            div()
                .relative()
                .flex_none()
                .shadow(page_shadow(cx))
                .child(
                    div()
                        .w(px(plan.disp_w))
                        .h(px(plan.disp_h))
                        .overflow_hidden()
                        .child(img(image).size_full().object_fit(ObjectFit::Fill)),
                )
                .into_any_element()
        } else {
            let (text, tone) = match error {
                Some(error) => (format!("这一页渲染失败\n{error}"), c.error),
                None => ("渲染中…".to_string(), c.muted),
            };
            div()
                .w(px(plan.disp_w))
                .h(px(plan.disp_h))
                .flex()
                .items_center()
                .justify_center()
                .flex_none()
                .bg(c.surface)
                .border_1()
                .border_color(c.border)
                .text_size(px(13.0))
                .text_color(tone)
                .child(SharedString::from(text))
                .into_any_element()
        };

        let total = self.info.pages.len().max(1);
        let progress = (self.index + 1) as f32 / total as f32;
        let floating = window.is_fullscreen();
        let hovered = self.controls_hovered;

        let mut bar = div()
            .id("player-controls")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .px(px(16.0));
        bar = if floating {
            bar.h(px(CONTROLS_H))
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .occlude()
                .bg(c.bg.opacity(CONTROLS_BG_ALPHA))
                .border_t_1()
                .border_color(c.border.opacity(CONTROLS_BORDER_ALPHA))
                .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
                .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                    if this.controls_hovered != *hovered {
                        this.controls_hovered = *hovered;
                        cx.notify();
                    }
                }))
        } else {
            bar.flex_none()
                .h(px(CONTROLS_H))
                .bg(c.panel)
                .border_t_1()
                .border_color(c.border)
        };

        let weak = self.player.clone();
        let controls = bar
            .child(
                div()
                    .id("player-filmstrip")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .overflow_x_scroll()
                    .children((0..self.info.pages.len()).map(|index| {
                        let active = index == self.index;
                        div()
                            .id(("film", index))
                            .flex_none()
                            .min_w(px(36.0))
                            .h(px(24.0))
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(if active { c.primary } else { c.border })
                            .bg(if active { c.primary_bg } else { c.surface })
                            .text_size(px(11.0))
                            .text_color(if active { c.primary } else { c.muted })
                            .cursor_pointer()
                            .child(SharedString::from((index + 1).to_string()))
                            .on_click(
                                cx.listener(move |this, _event, _window, cx| this.go(index, cx)),
                            )
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .w(px(96.0))
                    .child(div().text_size(px(12.0)).child(format!(
                        "{} / {}",
                        self.index + 1,
                        self.info.pages.len()
                    )))
                    .child(
                        div()
                            .w_full()
                            .h(px(3.0))
                            .rounded_full()
                            .bg(c.surface)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui_kit::relative(progress))
                                    .rounded_full()
                                    .bg(c.primary),
                            ),
                    ),
            )
            .child(widgets::section_label("主题", cx))
            .child(widgets::theme_dots(
                "player-theme",
                theme_id,
                move |id, window, cx| {
                    if let Some(player) = weak.upgrade() {
                        player.update(cx, |player, cx| player.set_theme(id, window, cx));
                    }
                },
                cx,
            ))
            .child(
                widgets::icon_button("player-stretch", self.stretch.icon(), self.stretch.hint())
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.cycle_stretch(true, cx);
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.0))
                    .text_color(c.muted)
                    .w(px(56.0))
                    .child(self.stretch.label()),
            )
            .child(
                widgets::icon_button(
                    "player-fullscreen",
                    if window.is_fullscreen() {
                        "minimize"
                    } else {
                        "maximize"
                    },
                    if window.is_fullscreen() {
                        "退出全屏 (F)"
                    } else {
                        "全屏 (F)"
                    },
                )
                .on_click(|_event, window, _cx| window.toggle_fullscreen()),
            )
            .child(
                widgets::icon_button("player-exit", "close", "关闭并回到首页 (Esc)")
                    .on_click(cx.listener(|this, _event, window, cx| this.exit(window, cx))),
            );

        // 浮动控制条：悬停淡入（与编辑器的演示同一条动画）。
        let controls: AnyElement = if floating {
            controls
                .with_animation(
                    ("player-controls-float", usize::from(hovered)),
                    Animation::new(CONTROLS_FADE),
                    move |bar, delta| {
                        let (opacity, lift) = if hovered {
                            (delta, 1.0 - delta)
                        } else {
                            (1.0 - delta, delta)
                        };
                        bar.opacity(opacity).bottom(px(-CONTROLS_LIFT * lift))
                    },
                )
                .into_any_element()
        } else {
            controls.into_any_element()
        };

        div()
            .id("player-presentation")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.on_key(event, window, cx)
            }))
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .bg(c.bg)
            .child(backdrop(cx))
            .child(
                div()
                    .id("player-stage-area")
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    // 等比（Contain）留的是黑边，补边（Pad）让主题底纹透出来：
                    // 这就是两者唯一的区别，现场一个是「像投影仪」，一个是「像幻灯片应用」。
                    .when(self.stretch == StretchMode::Contain, |area| {
                        area.bg(gpui_kit::rgb(0x000000))
                    })
                    .child(stage)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _event, _window, cx| {
                            if this.did_swipe {
                                this.did_swipe = false;
                                return;
                            }
                            this.step(1, cx);
                        }),
                    )
                    .on_scroll_wheel(cx.listener(
                        |this, event: &ScrollWheelEvent, _window, cx| this.on_swipe(event, cx),
                    ))
                    // 翻页箭头只在指针贴到「箭头所在的那一小块」时出现（现场反馈：常显会压住
                    // 幻灯片内容）。命中区只有 96×120，其余位置点击仍是「下一页」。
                    // 用 hover 命中区而不是 `on_mouse_move`：实测鼠标移动事件不会从舞台的
                    // 图片子节点冒泡上来，hover 是 GPUI 里可靠的那条路。
                    .child(
                        div()
                            .id("player-edge-left")
                            .absolute()
                            .top(gpui_kit::relative(0.5))
                            .mt(px(-EDGE_ZONE_H / 2.0))
                            .left_0()
                            .w(px(EDGE_ZONE_W))
                            .h(px(EDGE_ZONE_H))
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                if this.edge_left != *hovered {
                                    this.edge_left = *hovered;
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _event, _window, cx| {
                                    cx.stop_propagation();
                                    this.step(-1, cx);
                                }),
                            )
                            .when(self.edge_left, |zone| {
                                zone.child(nav_arrow("chevron-left", true, cx))
                            }),
                    )
                    .child(
                        div()
                            .id("player-edge-right")
                            .absolute()
                            .top(gpui_kit::relative(0.5))
                            .mt(px(-EDGE_ZONE_H / 2.0))
                            .right_0()
                            .w(px(EDGE_ZONE_W))
                            .h(px(EDGE_ZONE_H))
                            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                                if this.edge_right != *hovered {
                                    this.edge_right = *hovered;
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _event, _window, cx| {
                                    cx.stop_propagation();
                                    this.step(1, cx);
                                }),
                            )
                            .when(self.edge_right, |zone| {
                                zone.child(nav_arrow("chevron-right", false, cx))
                            }),
                    )
                    .when(self.opened_at.elapsed() < SHORTCUT_HINT, |area| {
                        area.child(
                            div()
                                .absolute()
                                .top(px(16.0))
                                .left_0()
                                .right_0()
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(8.0))
                                        .bg(c.panel)
                                        .border_1()
                                        .border_color(c.border)
                                        .text_size(px(12.0))
                                        .text_color(c.muted)
                                        .child(
                                            "← → 翻页 · S 切换铺法 · F 全屏 · Esc 退出全屏 / 回首页",
                                        ),
                                ),
                        )
                    }),
            )
            .child(controls)
    }
}

/// 舞台两侧的圆形翻页提示（纯视觉：点击由外层 [`EDGE_ZONE_W`] 命中区接管，
/// 这样箭头自己不需要命中盒，指针停在箭头上也不会让命中区「退出悬停」而闪烁）。
fn nav_arrow(icon: &str, left: bool, cx: &App) -> gpui_kit::Div {
    let c = cx.studio().colors;
    let button = div()
        .absolute()
        .top(gpui_kit::relative(0.5))
        .mt(px(-22.0))
        .size(px(44.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(c.panel)
        .border_1()
        .border_color(c.border)
        .text_color(c.muted)
        .child(carbon(icon));
    if left {
        button.left(px(16.0))
    } else {
        button.right(px(16.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(width: f32, height: f32) -> PageInfo {
        PageInfo { width, height }
    }

    fn plan(stretch: StretchMode, kind: SourceKind, avail: (f32, f32)) -> Plan {
        plan_for(page(1920.0, 1080.0), kind, stretch, avail, 1.0)
    }

    /// 等比：16:9 的画面放进更宽的舞台，高度顶满、左右留边。
    #[test]
    fn contain_fits_inside_the_stage() {
        let plan = plan(StretchMode::Contain, SourceKind::Pdf, (2000.0, 1000.0));
        assert!((plan.disp_h - 1000.0).abs() < 0.01);
        assert!((plan.disp_w - 1777.78).abs() < 0.1);
        assert!(plan.request.crop.is_none());
    }

    /// 拉伸：显示框就是舞台，PDF 直接按舞台像素网格出图（各向异性）。
    #[test]
    fn fill_rasters_to_the_whole_stage() {
        let plan = plan(StretchMode::Fill, SourceKind::Pdf, (2000.0, 1000.0));
        assert_eq!((plan.disp_w, plan.disp_h), (2000.0, 1000.0));
        assert_eq!(plan.request.width, 2048); // 2000 向上取到 64 的倍数
        assert_eq!(plan.request.height, 1024);
        assert!(plan.request.crop.is_none());
    }

    /// 裁切：出图按盖住的比例（比舞台大），再居中裁到舞台。
    #[test]
    fn cover_crops_the_overflow() {
        let plan = plan(StretchMode::Cover, SourceKind::Pdf, (2000.0, 1000.0));
        assert_eq!((plan.disp_w, plan.disp_h), (2000.0, 1000.0));
        let crop = plan.request.crop.expect("cover 必须裁切");
        assert!(crop.width <= plan.request.width);
        assert!(crop.height <= plan.request.height);
        // 16:9 的页面要在更扁的舞台上铺满，只能裁掉上下。
        assert!(crop.height < plan.request.height);
        // 裁切后的尺寸就是舞台像素（显示时 1:1）。
        assert_eq!(crop.width, 2000);
        assert_eq!(crop.height, 1000);
    }

    /// 补边不改几何，只是背景由舞台负责填色。
    #[test]
    fn pad_keeps_the_contain_geometry() {
        let contain = plan(StretchMode::Contain, SourceKind::Pdf, (2000.0, 1000.0));
        let pad = plan(StretchMode::Pad, SourceKind::Pdf, (2000.0, 1000.0));
        assert_eq!(contain.disp_w, pad.disp_w);
        assert_eq!(contain.request.width, pad.request.width);
    }

    /// `.keynn` 只能等比出图：拉伸时按较宽一边出像素，显示时贴满。
    #[test]
    fn deck_stretches_after_rendering() {
        let plan = plan(StretchMode::Fill, SourceKind::Deck, (2000.0, 1000.0));
        assert_eq!((plan.disp_w, plan.disp_h), (2000.0, 1000.0));
        // 2000 * 9/16 = 1125 高的等比图，比 1000 高，取宽的那边。
        assert_eq!(plan.request.width, 2048);
        assert!(plan.request.height > 1000);
    }

    /// 32:9 的页面在 16:9 的舞台上拉伸：出图就是舞台像素，不额外放大。
    #[test]
    fn wide_page_stretched_on_a_wide_screen_is_not_oversized() {
        let plan = plan_for(
            page(1920.0, 540.0),
            SourceKind::Pdf,
            StretchMode::Fill,
            (2560.0, 1440.0),
            1.0,
        );
        assert_eq!((plan.request.width, plan.request.height), (2560, 1440));
    }

    #[test]
    fn gestures_page_on_horizontal_travel_only() {
        let mut swipe = Swipe::default();
        swipe.push(TouchPhase::Started, (-20.0, 4.0));
        swipe.push(TouchPhase::Moved, (-45.0, -2.0));
        assert_eq!(swipe.take(), Some(1));
        let mut drag = Swipe::default();
        drag.push(TouchPhase::Started, (10.0, -80.0));
        assert_eq!(drag.take(), None);
    }
}
