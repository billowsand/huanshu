//! 页面来源：一个后台线程守着打开的文件，按请求光栅化。
//!
//! 为什么不是「每次渲染丢给 `tasks::run_bg`」：PDF 引擎（hayro）的文档与解析缓存只有一个
//! 线程能碰，而且它们不是 `Send`。所以文档在专用线程里创建、也只在这个线程里使用，
//! 界面线程只发「第几页、多大、怎么裁」和收 RGBA。
//!
//! 每页的画面尺寸可能各不相同（PDF 允许 4:3、16:9、竖版混排），所以请求里带的是目标像素网格，
//! 不是缩放系数 —— 拉伸播放就是在这里做的：`x_scale` 与 `y_scale` 各自算，
//! 光栅化出来的像素已经是拉伸后的，不需要再缩一次位图（那样字会糊）。
//!
//! `.keynn` 走同一个线程，只是渲染器换成 Typst（见 `keynn.rs`）：它只能等比出图，
//! 拉伸退回「按宽度出图 + 舞台贴满」，与编辑器里的演示一致。

use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::Arc;
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};

/// 一页的原始尺寸（PDF 用 pt；`.keynn` 用 16:9 画布的 CSS px）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageInfo {
    pub width: f32,
    pub height: f32,
}

impl PageInfo {
    /// 高宽比（高 / 宽），舞台几何用它。
    pub fn aspect(&self) -> f32 {
        if self.width > 0.0 {
            self.height / self.width
        } else {
            9.0 / 16.0
        }
    }
}

/// 画面从哪来。决定拉伸能不能在光栅化里做。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// 成品 PDF：可以按任意像素网格各向异性光栅化，拉伸无损。
    Pdf,
    /// 幻术工程包：Typst 只能等比出图，拉伸靠舞台缩放位图。
    Deck,
}

impl SourceKind {
    /// 光栅化能不能直接出「拉伸后」的像素。
    pub fn anisotropic(self) -> bool {
        matches!(self, SourceKind::Pdf)
    }
}

/// 一个打开的文件。
#[derive(Clone, Debug)]
pub struct DocumentInfo {
    pub title: String,
    pub pages: Vec<PageInfo>,
    pub kind: SourceKind,
}

/// 要光栅化的一页。
///
/// `width` × `height` 是**出图尺寸**；`crop` 非空时再按它从图里切一块出来
/// （「裁切铺满」就是这么做的：先按铺满的比例出图，再切掉溢出的边）。
#[derive(Clone, Copy, Debug)]
pub struct RasterRequest {
    pub page: usize,
    pub width: u32,
    pub height: u32,
    pub crop: Option<Crop>,
}

#[derive(Clone, Copy, Debug)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// 一页光栅化后的像素（RGBA8，自上而下）。
pub(crate) struct Raster {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// 后台线程交回来的一页。
pub struct Rendered {
    pub page: usize,
    /// 发起时的请求号：尺寸变了就丢掉旧结果。
    pub request: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// 后台线程的消息。
pub enum Reply {
    Rendered(Rendered),
    Failed {
        page: usize,
        request: u64,
        error: String,
    },
}

enum Job {
    Raster {
        request: RasterRequest,
        id: u64,
        /// 发起时的「代」：窗口尺寸或铺法一变就换代，旧请求在后台直接丢掉
        /// （否则队列里会排一串按旧尺寸的大图，当前页永远轮不到）。
        generation: u64,
    },
    /// `.keynn` 换主题：下一次渲染就用新的。
    Theme(String),
}

/// 一个已打开的文档 + 它的渲染线程。
pub struct Source {
    pub info: DocumentInfo,
    jobs: std_mpsc::Sender<Job>,
    /// 回信通道，交给界面层用 `cx.spawn` 逐条消费（[`Source::take_replies`] 取一次）。
    replies: Option<UnboundedReceiver<Reply>>,
    next_request: u64,
    generation: Arc<AtomicU64>,
}

impl Source {
    /// 打开文件并等后台线程报出页数（PDF 解析是惰性的，通常几毫秒）。
    ///
    /// `password` 只对加密的 `.keynn` 有意义。
    pub fn open(path: &Path, password: Option<String>) -> Result<Self, String> {
        if !path.exists() {
            return Err(format!("文件不存在：{}", path.display()));
        }
        let (meta_tx, meta_rx) = std_mpsc::channel();
        let (job_tx, job_rx) = std_mpsc::channel::<Job>();
        let (reply_tx, reply_rx) = futures::channel::mpsc::unbounded::<Reply>();
        let generation = Arc::new(AtomicU64::new(0));
        let worker_generation = generation.clone();
        let owned = path.to_path_buf();
        std::thread::Builder::new()
            .name("huanshu-player-raster".to_string())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || worker(owned, password, meta_tx, job_rx, reply_tx, worker_generation))
            .map_err(|error| format!("启动渲染线程失败：{error}"))?;
        let info = match meta_rx.recv_timeout(Duration::from_secs(30)) {
            Ok(Ok(info)) => info,
            Ok(Err(error)) => return Err(error),
            Err(std_mpsc::RecvTimeoutError::Timeout) => return Err("打开文件超时".to_string()),
            Err(std_mpsc::RecvTimeoutError::Disconnected) => {
                return Err("渲染线程意外退出".to_string())
            }
        };
        Ok(Self {
            info,
            jobs: job_tx,
            replies: Some(reply_rx),
            next_request: 0,
            generation,
        })
    }

    /// 取走回信通道（只能取一次；取走后 `Source` 只剩发请求的能力）。
    pub fn take_replies(&mut self) -> Option<UnboundedReceiver<Reply>> {
        self.replies.take()
    }

    /// 换代：队列里还没开工的旧请求会被后台直接丢掉。返回新的代号。
    pub fn begin_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// 排一页。返回值用来对消「回来时已经不是这一页了」的旧结果。
    pub fn request(&mut self, request: RasterRequest, generation: u64) -> Option<u64> {
        self.next_request += 1;
        let id = self.next_request;
        self.jobs
            .send(Job::Raster {
                request,
                id,
                generation,
            })
            .ok()
            .map(|()| id)
    }

    /// 换主题（只有 `.keynn` 需要；PDF 是成品画面，收到等于什么都没做）。
    pub fn set_theme(&self, theme: &str) {
        let _ = self.jobs.send(Job::Theme(theme.to_string()));
    }
}

/// 渲染线程：打开文档 → 报尺寸 → 一直处理渲染请求。
fn worker(
    path: PathBuf,
    password: Option<String>,
    meta: std_mpsc::Sender<Result<DocumentInfo, String>>,
    jobs: std_mpsc::Receiver<Job>,
    replies: UnboundedSender<Reply>,
    generation: Arc<AtomicU64>,
) {
    let mut doc = match Document::open(&path, password.as_deref()) {
        Ok(doc) => {
            if meta.send(Ok(doc.info().clone())).is_err() {
                return;
            }
            doc
        }
        Err(error) => {
            let _ = meta.send(Err(error));
            return;
        }
    };

    for job in jobs {
        match job {
            Job::Theme(theme) => doc.set_theme(&theme),
            Job::Raster {
                request,
                id,
                generation: job_generation,
            } => {
                // 窗口尺寸 / 铺法已经变了：这张图没人要了，跳过（界面层也已把在途表清空）。
                if job_generation < generation.load(Ordering::SeqCst) {
                    continue;
                }
                let page = request.page;
                // 一张坏页不该带走整个线程（后面的页还要播）。
                let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| doc.render(&request)));
                let reply = match outcome {
                    Ok(Ok(rendered)) => Reply::Rendered(Rendered {
                        page,
                        request: id,
                        width: rendered.width,
                        height: rendered.height,
                        pixels: rendered.pixels,
                    }),
                    Ok(Err(error)) => Reply::Failed {
                        page,
                        request: id,
                        error,
                    },
                    Err(_) => Reply::Failed {
                        page,
                        request: id,
                        error: "这一页渲染时崩溃了".to_string(),
                    },
                };
                if replies.unbounded_send(reply).is_err() {
                    return;
                }
            }
        }
    }
}

/// 打开的文档。两种来源在这一层合流，界面层只看到 [`DocumentInfo::kind`]。
pub(crate) enum Document {
    Pdf(PdfDocument),
    Deck(crate::player::keynn::DeckDocument),
}

impl Document {
    fn open(path: &Path, password: Option<&str>) -> Result<Self, String> {
        match extension(path).as_str() {
            "pdf" => Ok(Document::Pdf(PdfDocument::open(path)?)),
            "keynn" => Ok(Document::Deck(crate::player::keynn::DeckDocument::open(
                path,
                password.map(str::to_string),
            )?)),
            other => Err(format!("不支持的文件类型：.{other}（能播 PDF 与 .keynn）")),
        }
    }

    fn info(&self) -> &DocumentInfo {
        match self {
            Document::Pdf(doc) => &doc.info,
            Document::Deck(doc) => &doc.info,
        }
    }

    fn render(&mut self, request: &RasterRequest) -> Result<Raster, String> {
        match self {
            Document::Pdf(doc) => doc.render(request),
            Document::Deck(doc) => doc.render(request),
        }
    }

    fn set_theme(&mut self, theme: &str) {
        if let Document::Deck(doc) = self {
            doc.set_theme(theme);
        }
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

// ── PDF ───────────────────────────────────────────────────────────────────────

pub(crate) struct PdfDocument {
    pdf: hayro::hayro_syntax::Pdf,
    info: DocumentInfo,
}

impl PdfDocument {
    fn open(path: &Path) -> Result<Self, String> {
        let title = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("未命名")
            .to_string();
        let bytes = std::fs::read(path).map_err(|error| format!("读取失败：{error}"))?;
        let pdf = hayro::hayro_syntax::Pdf::new(bytes)
            .map_err(|error| format!("PDF 打不开：{error:?}"))?;
        let pages: Vec<PageInfo> = pdf
            .pages()
            .iter()
            .map(|page| {
                let (width, height) = page.render_dimensions();
                PageInfo { width, height }
            })
            .collect();
        if pages.is_empty() {
            return Err("这份 PDF 没有页面".to_string());
        }
        Ok(Self {
            pdf,
            info: DocumentInfo {
                title,
                pages,
                kind: SourceKind::Pdf,
            },
        })
    }

    fn render(&mut self, request: &RasterRequest) -> Result<Raster, String> {
        let page = self
            .pdf
            .pages()
            .iter()
            .nth(request.page)
            .ok_or_else(|| format!("没有第 {} 页", request.page + 1))?;
        let (page_width, page_height) = page.render_dimensions();
        if page_width <= 0.0 || page_height <= 0.0 {
            return Err("这一页没有有效尺寸".to_string());
        }

        // 出图像素：裁切时只有裁切框那么大（「裁切铺满」因此不会先生成一张超大的整页图）。
        let (out_w, out_h) = match request.crop {
            Some(crop) => (crop.width, crop.height),
            None => (request.width, request.height),
        };
        // 页面单位 → 像素：两个方向各自算，拉伸（各向异性）就发生在这里。
        let sx = request.width as f64 / page_width as f64;
        let sy = request.height as f64 / page_height as f64;
        let offset = match request.crop {
            Some(crop) => (-(crop.x as f64), -(crop.y as f64)),
            None => (0.0, 0.0),
        };
        let initial = page.initial_transform(true);
        let transform = hayro::kurbo::Affine::translate(offset)
            * hayro::kurbo::Affine::scale_non_uniform(sx, sy)
            * hayro::hayro_interpret::util::TransformExt::to_kurbo(&initial);

        let cache = hayro::RenderCache::new();
        let interpreter = hayro::hayro_interpret::InterpreterSettings::default();
        let settings = hayro::RenderSettings::default();
        let mut ctx = hayro::vello_cpu::RenderContext::new(out_w as u16, out_h as u16);
        let mut pixmap = hayro::vello_cpu::Pixmap::new(out_w as u16, out_h as u16);
        let mut resources = hayro::vello_cpu::Resources::default();
        hayro::render_into(&page, &cache, &interpreter, &settings, &mut ctx, transform);
        ctx.flush();
        // 白底：PDF 页面本身可能是透明的，舞台后面就是屏幕，必须自己垫底。
        ctx.render_with(
            &mut pixmap,
            &mut resources,
            hayro::vello_cpu::RasterizerSettings {
                target_init: hayro::vello_cpu::TargetInit::Clear(
                    hayro::vello_cpu::color::palette::css::WHITE,
                ),
                ..Default::default()
            },
        );

        // vello 的像素是**预乘** RGBA；页面垫了不透明白底（alpha 恒为 255），
        // 所以预乘与直通的数值相同，直接换通道即可。
        Ok(Raster {
            width: out_w,
            height: out_h,
            pixels: pixmap.data_as_u8_slice().to_vec(),
        })
    }
}

/// 从 RGBA8 图里切一块（超出边界的部分裁掉）。
pub(crate) fn crop_rgba(
    pixels: &[u8],
    width: u32,
    height: u32,
    crop: Crop,
) -> Result<Vec<u8>, String> {
    let x = crop.x.min(width);
    let y = crop.y.min(height);
    let crop_width = crop.width.min(width.saturating_sub(x));
    let crop_height = crop.height.min(height.saturating_sub(y));
    if crop_width == 0 || crop_height == 0 {
        return Err("裁切区域为空".to_string());
    }
    let row_bytes = crop_width as usize * 4;
    let mut out = Vec::with_capacity(row_bytes * crop_height as usize);
    for row in 0..crop_height {
        let start = ((y + row) as usize * width as usize + x as usize) * 4;
        out.extend_from_slice(&pixels[start..start + row_bytes]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_takes_the_centre_pixel() {
        // 2x2 的 RGBA 图：16 字节，每像素 4 字节。
        let pixels: Vec<u8> = (1..=16).collect();
        let out = crop_rgba(
            &pixels,
            2,
            2,
            Crop {
                x: 1,
                y: 1,
                width: 1,
                height: 1,
            },
        )
        .unwrap();
        assert_eq!(out, vec![13, 14, 15, 16]);
    }

    #[test]
    fn crop_clamps_to_the_image() {
        let pixels: Vec<u8> = vec![0; 4 * 4 * 4];
        let out = crop_rgba(
            &pixels,
            4,
            4,
            Crop {
                x: 3,
                y: 3,
                width: 10,
                height: 10,
            },
        )
        .unwrap();
        assert_eq!(out.len(), 4);
    }

    #[test]
    fn aspect_is_height_over_width() {
        let page = PageInfo {
            width: 1920.0,
            height: 540.0,
        };
        assert!((page.aspect() - 0.28125).abs() < 1e-6);
    }

    #[test]
    fn only_pdf_rasters_anisotropically() {
        assert!(SourceKind::Pdf.anisotropic());
        assert!(!SourceKind::Deck.anisotropic());
    }
}
