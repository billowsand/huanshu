# PDF 播放器（独立应用）：可行性与设计

> 状态：**已实现（2026-12-01，v1）**。产品决定：主题只换播放器外壳、幻灯片内容不跟着换；
> 输入同时接受任意 PDF 与 `.keynn`；跳过 v0 直接产品化（演示体验已在编辑器里验证过）。
> 实现位置：`apps/huanshu-native/src/player/`，第二个 bin 是 `huanshu-player`
> （`apps/huanshu-native` 已改成 lib + 两个 bin）。打包：`scripts/package-native.ps1 -Player`。
>
> 兑现的能力：打开即全屏、←→/空格/PageUp/PageDown/Home/End 翻页、点舞台翻页、触摸滑动、
> 胶片条跳页、主题圆点（外壳）、三种铺法（等比 / 拉伸 / 补边）、字体设置
> （首页 / 播放控制条 / `--fonts`）、F 全屏、
> Esc 先退全屏再回首页、首页 + 最近打开 + 拖入文件、加密 `.keynn` 密码框、`--theme` / `--stretch` 启动参数。
>
> 尚未做：全览缩略图、切页动画、遥控器黑屏/白屏、演讲者视图、播放视图与编辑器 `present.rs` 合并
> （详见第 10 节）。
>
> 文中的耗时是在本机（Windows，release，2026-12-01）用一个 40 行的探针程序实测的，探针与数据在文末「实测记录」。

## 0. 结论

**能做，而且比预想便宜。** 三条判断：

1. **播放体验可以照搬**。现有演示覆盖层（`apps/huanshu-native/src/present.rs`，780 行）已经把
   全屏铺满、拉伸/等比、全览、胶片条、触摸滑动、浮动控制条、Esc 语义全部做完了。它是「页面来源无关」的，
   只要把「一页画面从哪来」抽出来，换成 PDF 页面即可。
2. **PDF 光栅化不是障碍**。hayro（纯 Rust，Apache-2.0/MIT）渲染一份 4.6 MB、25 页的 32:9 图文牌组：
   每页 1920 宽约 **40–60 ms**，4K 宽 **171 ms**，25 张缩略图一共 **162 ms**；拉伸到 1920×1080 **125 ms**。
   这个量级足够做「翻页即出图」。
3. **唯一想清楚的是「主题」**。PDF 是烘焙好的成品画面，改主题**不能**作用于幻灯片内容——
   只能换播放器外壳。要让主题真的换掉幻灯片，必须拿到源数据（见第 2 节）。

## 1. 现在这套演示是怎么工作的（事实）

- `present.rs` 是一个盖在窗口上的覆盖层，不是新窗口；打开即全屏，Esc 先关全览 / 再退全屏 / 再退演示。
- 画面来源是 `SlideImages`（`slides.rs`）包 `huanshu_core::preview::PreviewCache`：
  牌组 JSON → Typst 光栅化成 PNG → GPUI 位图，按「当前页 −1 … +3」预取，`max_cached` 10。
- **换主题 = 整副重渲**（`PreviewStyle.theme` 进了缓存键），所以今天的主题圆点是真换幻灯片。
- **拉伸 = `ObjectFit::Fill` + 提高光栅宽度**：`raster_w = max(stage_w, stage_h / aspect)`
  （`present.rs:299-303`），再把位图非等比贴满舞台。
- 依赖：`ShellHandle`（换主题、关演示）、`StudioExt`（`cx.studio()` 主题 token）、`widgets`、`icons`。
- 缩略图/演示/PDF 共用一套 Typst 渲染；主程序二进制 85.8 MB（Typst + 字体 + SQLite 都在里面）。

## 2. 硬约束：PDF 是画面，不是数据

这是整个需求里唯一的「不能靠工程绕过去」的点，必须先说清：

| 想做的事 | PDF 能做到吗 | 说明 |
|---|---|---|
| 全屏播放、翻页、全览、胶片条、滑动 | ✅ | 与今天的 UI 完全一致 |
| **拉伸铺满**（含异形屏 / LED 墙） | ✅ 而且更好 | 见第 4 节，可以让光栅化本身按拉伸后的像素网格出图，字不糊 |
| 换主题后**幻灯片内容**跟着变 | ❌ | 画面已经烘焙成矢量+位图，改不了 |
| 换播放器**外壳**主题（背景底纹、控制条、胶片条） | ✅ | 与今天 6 套主题同一套 token |

真要「换主题时幻灯片也换」，只有三条路：

- **R1 只换外壳**（v1 默认）。主题圆点在播放器里变成「播放器外观」，或干脆隐藏。诚实、零成本。
- **R2 内嵌源数据**：幻术导出 PDF 时用 Typst 0.15.1 的 `pdf.attach(...)`（`typst-library/src/pdf/attach.rs`
  的 `AttachElem`，可带原始 bytes）塞一份 `deck.json`。播放器识别到就改走 Typst 重渲染，
  主题、字号、矢量清晰度、超宽比例全部与今天一致；没内嵌的第三方 PDF 自动退回光栅播放。
  代价：PDF 体积变大、**等于把牌组明文塞进 PDF**（加密导出要跳过）、播放器要链 Typst（二进制涨回 ~85 MB）。
- **R3 播设计文件**：播放器直接打开 `.keynn` / `deck.json`，PDF 只当导出物。能力最全，但就不是「PDF 播放器」了。

建议 v1 做 R1，把 R2/R3 留成同一条「源数据在，就走重渲染」的升级路径（见第 6 节里程碑）。

## 3. 技术选型（实测）

### 3.1 引擎：hayro 0.9.0

- `hayro` 纯 Rust、CPU、`#![forbid(unsafe_code)]`、Apache-2.0 OR MIT，与项目许可证一致。
- **不用分发 DLL**（对比 pdfium：成熟但要把 ~10 MB 的 pdfium 动态库按平台打包、动态加载）。
- **注意版本**：`typst-render 0.15.1` 已经依赖 `hayro 0.7.1`（所以它本来就在依赖树里），
  但 0.7.1 没有图像缩放的 SIMD 路径，同一份牌组要 **1000–1500 ms/页**；0.9.0 只要 **40–60 ms/页**（0.8 起
  默认开 `simd`，0.9 增加了字形缓存与 hinting）。**播放器必须显式依赖 0.9**，与 typst 的 0.7.1 并存
  （两版共存只是多编一次，不影响运行）。
- 已知短板：加密 PDF 支持不完整（有 `Pdf::new_with_password`，README 仍标「不支持」，需实测）、
  部分混合模式/knockout 不渲染、0.x API 变动频繁（0.9 的 `render` 比 0.7 多一个 `PixmapSettings` 参数）。
  → 用一个薄适配层（`PdfEngine`）把 hayro 隔离在一个文件里；真遇到渲染不对的文件再评估 pdfium 兜底。

### 3.2 已知量级（本机实测，见文末）

| 场景 | 耗时 |
|---|---|
| 打开 4.58 MB / 25 页 PDF（解析） | < 5 ms（页面惰性解析） |
| 单页 1920 宽（图文 32:9 牌组） | 39–60 ms |
| 单页 3840 宽 | 171 ms |
| 单页拉伸到 1920×1080（x/y 不同缩放） | 125 ms |
| 25 页缩略图（240 宽）批量 | 162 ms |
| 纯矢量 0.8 MB 牌组单页 1920 宽 | 10 ms |

### 3.3 不需要的东西

播放器**不依赖** `huanshu-core`：不读 SQLite、不扫系统字体（PDF 自带字体）、不需要生成服务。
好处是冷启动没有今天那 0.5 秒字体扫描，二进制可望在 20 MB 上下；代价是设置要有自己的一份存储。

## 4. 播放器设计要点

### 4.1 页面来源抽象

```rust
pub trait PageSource {
    fn len(&self) -> usize;
    fn size(&self, index: usize) -> (f32, f32);   // 每页自己的尺寸（PDF 可以每页不同）
    fn title(&self, index: usize) -> Option<&str>;
    /// 目标像素网格（已经包含拉伸）：返回 RGBA 位图
    fn render(&mut self, index: usize, width: u32, height: u32, stretch: bool) -> Result<Image, String>;
}
```

`PdfSource` 是 v1 的唯一实现；将来 `DeckSource`（Typst 重渲染）与它并列，视图不用改。

### 4.2 拉伸：用「各向异性光栅化」，不是缩放位图

今天 Typst 的做法是先按较宽的一边出图再 `Fill` 贴上去（因为 Typst 只能等比出图）。
PDF 可以直接**按拉伸后的目标像素网格出图**：

```rust
PixmapSettings { x_scale: w / page_w, y_scale: h / page_h, .. }
```

实测 32:9 的页面拉到 1920×1080，字仍是 1:1 的清晰笔画（见探针截图）。这比「先渲染再拉伸」好一个档次，
也省内存（出的就是屏幕像素数，不是 `max(w, h/aspect)` 那种放大几倍的光栅）。

### 4.3 铺法：三种，不是四种

现场（投影 / LED 墙 / 竖屏）真正需要的往往不是「压扁」：

| 模式 | 行为 | 适用 |
|---|---|---|
| 等比留边 `contain` | 完整可见、四周黑边 | 标准投影 |
| 拉伸铺满 `fill` | 双向各向异性 | 要求铺满、能接受比例失真 |
| 补边 `pad` | 等比 + 空白区域填主题底色 | 不想变形也舍不得裁 |

`S` 循环切换，`Shift+S` 反向；模式与主题一样记忆到设置里。
最初设计里的「裁切铺满 `cover`」已删除（现场不如等比/补边直观）；旧设置里的 `cover`
读档时落到 `pad`，不裁掉任何内容。

### 4.4 每页比例可以不同

PDF 允许一页 4:3、下一页 16:9、再来一页竖版。舞台按**当前页**的比例算，全览的卡片高按每页自己的比例
（今天的 `present.rs` 用一个全局 `aspect`，要改成 per-page）。`.keynn` 例外：Typst 整副牌组共用
`ExportOptions.aspect_ratio`，所以播放器统一按项目比例（缺省取第一页）定舞台。

### 4.5 像素预算

`max_cached` 不能照抄今天的 10：4K 一页 RGBA 是 33 MB，10 页 330 MB。建议：
- 单页光栅上限（例如宽 ≤ 3840 或 ≤ 32 MB），超过就降采样；
- 缓存按「当前 ±1 张全尺寸 + 缩略图」算，2K 屏一般 4 张足够；
- 长跑验证沿用「每 100ms 翻页 5 分钟看工作集」的老办法。

### 4.6 现场细节（决定这个应用好不好用）

- 打开即全屏；鼠标静止 2 秒隐藏，动一下回来；
- 遥控器/点击器：`PageDown/PageUp/Space/Backspace/F5/Home/End`，另加 `B` 黑屏、`W` 白屏（讲者临时遮挡）；
- 防误触：`Esc` 在演示中默认只退出全屏或需要二次确认（现场遥控器很容易误按，做成设置项）；
- 记住「上次的拉伸模式 / 主题 / 是否显示控制条」，按机器记忆；
- 单实例：双击第二个 PDF 复用同一窗口；
- 最近文件列表（首页）；
- 文件关联（`.pdf` 双击用播放器打开）放进安装器，做成可选，别抢系统默认。

## 5. 代码归属

> **实际落地与本节建议不同**：为了复用主题 token、控件、图标、平台层与密码框，
> 播放器没有另起 `crates/slide-player`，而是把 `apps/huanshu-native` 改成 lib + 第二个 bin，
> 代码在 `apps/huanshu-native/src/player/`。见第 10 节。

推荐：

```
crates/slide-player/     ← 视图 + 页面来源抽象（不含窗口、不含打包）
  source.rs              PageSource trait + PdfSource（hayro 适配层）
  cache.rs               光栅缓存（wanted / 预取 / drop_image 纪律）
  view.rs                全览、胶片条、控制条、按键、手势（从 present.rs 抽出来）
  chrome.rs              外壳主题底纹（与 theme/presentation.rs 同源）
apps/huanshu-player/     ← 窗口、文件打开、最近文件、设置、CLI、打包
```

两条纪律：

1. **播放器不要依赖 `huanshu-core`**（SQLite/reqwest/argon2 都会跟着进来，二进制和冷启动都废了）。
2. **别复制一份 `present.rs`**。视图抽成 crate 后，主应用的演示也接过来（`DeckSource` 包现有的 `SlideImages`），
   否则两套演示 UI 必然漂移——这正是 `CLAUDE.md` 反复强调的「单一实现」。
   如果担心动到已发布的演示体验，可以先让播放器接、主应用下一版再接，但中间要记 TODO，不能长期分叉。

## 6. 里程碑与工作量（一人）

| 阶段 | 内容 | 工作量 | 产出 |
|---|---|---|---|
| **v0 现场验证** | 现有 exe 加 `--present-pdf <文件>`：hayro 接进来、光栅缓存、S 拉伸，直接进演示层 | 3–5 天 | 能拿真实 PDF 在真投影/LED 屏上试，验证 hayro 画质 |
| **v1 独立应用** | 抽 `slide-player` crate（视图 + 源）、新建 `apps/huanshu-player`、主题外壳、拉伸 4 态、最近文件、设置记忆、单实例、打包 | 10–15 天 | 可安装的独立播放器（PDF） |
| **v2 源数据模式**（可选） | 播放器加 `DeckSource`：打开 `.keynn` / `deck.json` 走 Typst 重渲染，主题真正生效 | 5–8 天 | 一个应用两种输入，能力按源数据降级 |
| **v3 PDF 内嵌源**（可选） | 导出侧 `pdf.attach("deck.json")` + 播放器识别 | 3–5 天 | 幻术导出的 PDF 自带「换主题」能力 |

v0 的意义是把「hayro 画质」这个最大风险在 5 天内证伪或证实；v1 才是产品化。

## 7. 风险

| 风险 | 影响 | 对策 |
|---|---|---|
| hayro 渲染不对某些真实 PDF（企业模板、PPT 导出、混合模式） | 画面错、缺图 | 用 30–50 份真实 PDF 做视觉回归（与 Chrome 截图对比）；错得离谱再评 pdfium 兜底 |
| hayro 0.x API 频繁 breaking（0.7→0.9 已改签名） | 升级成本 | 适配层隔离在 `source.rs` 一个文件；锁死小版本，升级时只改适配层 |
| 加密 PDF / 权限限制 | 打不开 | 明确报错文案；`new_with_password` 实测后再决定要不要做密码框 |
| 双份 UI 漂移 | 维护债 | 视图必须共用（第 5 节纪律 2） |
| 第二套安装器/签名/文件关联 | 发布成本 | `scripts/package-native.*` 已有单应用流程，复制改造；先出绿色版 exe |
| 主题预期落空 | 用户失望 | 界面上说清「PDF 的主题在导出时就定了」，或直接走 v2 |

## 8. 验收清单

- 16:9 / 32:9 / 竖屏 / 4K 四种屏幕上，`contain` / `fill` / `pad` 都正确；
- 20 份真实 PDF（幻术导出 / PowerPoint / Keynote / WPS 各若干）逐页对照 Chrome 截图无明显差异；
- 翻页到 P99 帧延迟 < 120 ms（预取生效），随机跳页 < 250 ms；
- 100 页 100 MB PDF 打开 < 1 s，内存长跑稳定；
- 退出后不留后台进程、不改用户任何数据（播放器没有业务数据目录）。

## 9. 待定（需要拍板）

> 已拍板：主题只换外壳（R1）、输入为任意 PDF + `.keynn`、跳过 v0 直接产品化。
> 下面的问题保留作决策记录。

1. **主题的语义**：只换播放器外壳（R1），还是要让幻灯片内容跟着换（R2/R3）？
2. **输入范围**：只播任意 PDF，还是也接受 `.keynn`/`deck.json`？后者是「一个应用两种能力」的地基。
3. **是否要 v0 先做**：花 5 天在真机上验 hayro 画质，再决定要不要为它写一个产品。

## 实测记录（2026-12-01，Windows）

探针：`%TEMP%\hayro-probe`，40 行，`hayro 0.7.1` / `0.9.0` 各编一次，样本取仓库内的
`keynote/幻述产品演说.pdf`（0.83 MB，28 页，960×540pt 纯矢量）与
`target/verify/release-smoke.pdf`（4.58 MB，25 页，1920×540pt 图文）。

```
hayro 0.9.0, release:
  release-smoke.pdf  page 0..5 @1920 宽: 51 / 39 / 45 / 52 / 53 / 43 ms
  page 0 @3840: 171 ms
  25 页缩略图 @240 宽: 162 ms 合计
  page 0 拉伸到 1920x1080: 125 ms
hayro 0.7.1（typst 0.15.1 钉的版本，同样的页面）:
  page 0..5 @1920 宽: 1384 / 1016 / 1045 / 1025 / 1023 / 1017 ms
  page 0 拉伸到 1920x1080: 2897 ms
```

截图：`out9/p1-native.png`（32:9 原比例，1920×540）与 `out9/p1-stretch-fill-16to9.png`
（拉到 16:9，字形压扁但笔画 1:1 清晰）。

## 10. 实现现状（v1，2026-12-01）

### 文件

| 文件 | 作用 |
|---|---|
| `apps/huanshu-native/src/lib.rs` | crate 改成 lib：`pub fn run()` 是编辑器入口；播放器共用主题、控件、平台层 |
| `apps/huanshu-native/src/main.rs` | `huanshu-native` 的 bin，一行 |
| `apps/huanshu-native/src/bin/player.rs` | `huanshu-player` 的 bin，一行 |
| `src/player/mod.rs` | `run()`、命令行、根视图（首页 / 播放中）、开文件、丢文件、密码框、换主题 |
| `src/player/source.rs` | 后台渲染线程、`Source`/`DocumentInfo`/`RasterRequest`、PDF 适配层、`crop_rgba` |
| `src/player/keynn.rs` | `.keynn` 读取（zip + AES-GCM）、素材注入、Typst 重渲染 |
| `src/player/presentation.rs` | 舞台几何（`plan_for`）、缓存/预取/换代、胶片条、控制条、按键、滑动 |
| `src/player/settings.rs` | `player.json`：主题、铺法、最近打开 |

### 与最初设计的差异（都有实测依据）

- **没有另起 crate**：直接复用编辑器的主题与控件，省掉一整层抽象；代价是播放器二进制也带着
  编辑器依赖（73.6 MB vs 编辑器 85.8 MB）。真要瘦身时再把 `src/player/` 连同一小撮依赖抽出去。
- **换代取消**：切铺法 / 改窗口尺寸时 `Source::begin_generation()`，后台丢弃旧代号的请求。
  没有它，队列里会排一串旧尺寸的大图，页面卡在「渲染中…」（第一版实测复现过）。
- **等比与补边的唯一区别是留边颜色**：等比留黑（像投影仪），补边让主题底纹透出来。
- **`.keynn` 换主题会重渲**：它是源数据；PDF 不重渲（成品画面）。
- **打开在后台**：PDF 解析 / `.keynn` 解密 / 等页数都不占 UI 线程，首页显示「正在打开…」。
- **字体设置是播放器自己的**：存在 `player.json`，`.keynn` 用它现渲染（改完立即重渲），
  PDF 不受影响；旧档从 `bootstrap.json` 迁一次后不再依赖编辑器。
- 加密 `.keynn` 用 `password_dialog`（`PasswordMode::Decrypt`），密码错了把错误写回框里重试。

### 怎么跑 / 怎么验

```powershell
# 开发
cargo run -p huanshu-native --bin huanshu-player -- target/verify/release-smoke.pdf
cargo run -p huanshu-native --bin huanshu-player -- x.keynn --theme light-notes --stretch pad

# 单测（铺法几何、手势、最近打开、加密包往返）
cargo test -p huanshu-native --lib player

# 打包（便携 exe，到 dist-package/huanshu-player_windows_x64.exe）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-native.ps1 -Player

# 截图（真机自动驱动；-ExePath/-File 是给播放器加的两个参数）
powershell -NoProfile -ExecutionPolicy Bypass -File apps/huanshu-native/tools/drive.ps1 `
  -ExePath target\debug\huanshu-player.exe -File target\verify\release-smoke.pdf `
  -Out target\player-shots -Steps "shot:fill;key:s;wait:4;shot:pad"
```

已验证：16:9 PDF 全屏、32:9 PDF 的三种铺法、`.keynn`（矢量与图片牌组）、加密 `.keynn` 往返、
首页 + 最近打开、release 便携 exe、编辑器 bin 未受影响（107 个 lib 测试通过、首页截图正常）。

**没验证**：真实 4K 触屏 / 遥控器上的手感；`Esc` 在退出全屏后第二次按键在自动化里偶尔丢焦点
（Windows 的前台窗口限制，人工操作正常）。

### 下一步（按价值排）

1. **把 `present.rs` 并到 `player::presentation`**：现在播放器与编辑器的演示是两份实现（编辑器还多了
   全览缩略图与「换主题重渲」）。合并时把 `SlideImages` 包成 `DeckSource` 即可，别让它们长期分叉。
2. **全览（O）**：播放器还没有缩略图网格；PDF 的缩略图很便宜（25 页 162 ms 实测），直接复用缓存。
3. **现场细节**：黑屏/白屏（B/W）、鼠标静止自动隐藏、Esc 二次确认、单实例、文件关联。
4. **PDF 内嵌牌组**（第 2 节 R2）：导出时 `pdf.attach`，播放器识别后对第三方也能换主题。
