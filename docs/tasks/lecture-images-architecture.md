# 讲稿配图与章节架构（2026-11-30）

把《讲稿_40分钟版》生成成 32:9 牌组时，文稿本身带 7 张真实截图，并且口播稿希望按
「形式变化 / 技术地图 / 问题分析 / 能力重塑 / 基础支撑 / 总结」六部分组织。这一轮把两件事一起做掉：
**文稿配图进入生成链路**，以及**H2 章节 / H3 页面的架构目录**。

## 输入

`target/verify/lecture-structured.md`（由原稿预处理，保留正文、删掉使用说明/时间/PPT 提示/附录表格）：

- 6 个 `##` 章节：形式变化（3 页）、技术地图（5 页）、问题分析（1 页）、能力重塑（3 页）、基础支撑（3 页）、总结（1 页）；
- 16 个 `###` 页面；
- 7 张图：`img/02_reddit_subreddit.png`、`03_spiderweb.jpg`、`06_krebs_hijackers.png`、`08_bluesky.png`、
  `08_mastodon.png`、`09_polymarket_homepage.png`、`12_truthsocial.png`（尺寸从 908×1502 到 2880×1800）。

`generate_deck` 示例先把这些图导入素材库（`media:<id>`），再把文稿里的引用改写成 `media:<id>`；
有 H3 时用 `h3` 粒度生成。

## 链路改动

1. `input.rs`：`![说明](ref)` 解析成 `PageImage`（引用 + alt 图注；空行后的单层斜体行覆盖图注），
   图片行与图注都不进正文；文档标题后、任何 H2 前的图忽略。
2. `types.rs`：`PagePlan.images` / `PageImage { reference, caption, width, height }`。
3. `planning.rs`：图片随 H2/H3 进入页面计划；`forced_kind_reason` 对有图页返回 `Media`（与 `chart_focus` 同理：
   换模板会静默丢图）。
4. `services/generation.rs`：`fill_page_image_sizes` 从 `media_assets` 把像素尺寸补进页面计划。
5. `normalize.rs`：`ensure_media_from_page_plan` 在校验前和每轮 repair 后挂 `media_items`（去重、限 6 张），
   图注经 `short_caption` 清洗（去来源括注、标点处收住、未闭合括注丢掉），并调用构图算法。
6. `slides.rs`：`media` 的内容提示词只让模型写 2-6 条解读要点；schema hint 移除 `media_items` / `media_layout`。
7. `utils.rs`：`media` 的 schema hint 去掉 `media_items` / `media_layout`（由代码挂载）。

## 构图算法

### 选相对位置（`media_placement::choose_layout`）

对 right / left / top / bottom 四种构图，按**图片实际显示面积**打分：

- 画布宽 × 高扣除 frame 与标题行；`right` / `left` 的图片区 = 正文宽 − 文字栏 − 间隙，高 = 正文高；
- `top` / `bottom` 的图片区 = 正文宽 × 正文高的 55%；
- 每张图按 `object-contain` 缩放，**位图不放大**（`min(scale, 1)`），按张数切格（超宽一行、16:9 的 1/2/1+2/2×2/3×2）。

面积最大者胜；没有文字 → `gallery`；左右面积通常相同，按页序奇偶交替（`right` / `left`），避免整副牌组
每页图都在同一侧。

### 图片栏宽度（`media.typ::media-column-share`）

固定 8/12 的图片区对竖截图是灾难：908×1502 只能显示 336×560，两侧留下大片空底。现在按
「所有图并排的自然宽度 / 正文宽度」算占比，夹在 **16%–72%**：

- 竖截图 0.60 → 16% 下限，图片几乎贴着图片栏；
- 1.6 的截图 → 58%；
- 两张 1.33 + 1.76 并排 → 72% 上限。

文字区超过正文宽 48% 且至少 2 条要点时，要点排成两栏（竖图页因此是“窄图片栏 + 两栏文字”）。

## 结果

- 25 页 = 封面 + 提纲总览 + 6 张章节导览（`section_intro`）+ 16 个内容页 + 结尾；
- 6 个图文页（4/5/9/11/12/17）：页面 4/5/9/12/17 单图、11 双图；构图 `right` / `left` 交替；
- 其他内容页：process 2、feature_grid 3、compare 2、split_layers 2、center_grid 1；
- 全文 **0 个省略号**、渲染 0 溢出；PDF 25 页、4.4 MB（图片内嵌）。

## 交付物

- `target/verify/lecture-32x9-图文.pdf`（应用字体导出）
- `target/verify/lecture-32x9-图文.keynn`（可导入应用继续编辑）
- `target/verify/lecture-img-final-sheet.png`（25 页联系表）
- `target/verify/lecture-img-final-png/`（逐页 3840×1080）
- `target/verify/final-img-shots2/`（应用内第三步）

## 已知边界

- 竖截图在 32:9 上受页面高度限制，最大约 336×560 CSS；不再放大（会糊），只能靠“窄图片栏”把空白压到最小。
- 不支持裁切/填充（`contain` 固定），竖长 Reddit 截图里的字在海报尺寸下不可读；需要“可读”得裁切或换更短的截图。
- 「问题分析」「总结」只有一个子页，章节导览只有一行卡片；作为过渡页可接受，要更饱满可改成章节扉页版式。
- 图片来自文稿作者；生成器不做视觉配对，也不从素材库自动挑图。
