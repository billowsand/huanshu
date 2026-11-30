# 任务：素材从「AI 猜页」改为「按页插入」

> 2026-11-29 设计稿。目标是把素材从「生成期由视觉模型配对」改成「生成后在指定页显式插入」，
> 并让一页里的多张图片有清晰、确定的排版。本文是实现依据；动手前先读 `CLAUDE.md` 的
> 「素材库图片与生成链路」「图文配对（生成时，Phase 1b）」「新增一个 Slide 模板的标准流程」。

## 1. 结论

1. **生成期不再做图文配对**。`run_pipeline` 的 Phase 1b（`generator/media_match.rs`）整段删除，
   素材不再进入生成提示词，也不再用 `preferred_assets` 影响版式选择。生成出来的牌组是纯文字牌组。
2. **素材成为幻灯片上的显式数据**：新增 `SlideBlueprint.media_items`（引用 + 图注）与
   `media_layout`（文字左右上下 / 纯图 / 主图+缩略）。用户在第三步按页插入、删除、排序、改图注。
3. **新增「图文」版式 `media`**：文字与多图的多种布局；图片区按 1 / 2 / 3 / 4 张分别构图
   （单图、双列、左一右二、四宫格），5–6 张用六宫格或主图+缩略。
   一页最多 6 张；想要「一张一张放」时，编辑器把这一页拆成连续多页。
4. **页码就是牌组顺序**（封面 = 第 1 页），素材挂在幻灯片上，因此跟着页走：
   换页、插页、删页后图片仍在原来那一页，页码自然变化。
5. **页内轮播不做**。当前渲染链一页 = 一个 Typst 渲染页 = 一个 PDF 页；轮播会破坏
   缩略图、`index`、单页重试与 PDF 的一致性。需要「幻灯片式」时用「拆页」，编辑、演示、PDF 三处一致。

## 2. 现状与问题

现在的链路：

```
第一步上传素材 → 多模态模型写图注 → 生成 Phase 1b：整篇大纲 + 单图 → 模型猜 page_id
→ preferred_assets → 页面提示词 → 只有 spotlight 能显示图片
```

实践中的问题：

- **页码是模型猜的**：`page_id` 只是白名单校验，模型选错页没有任何确定性约束；
- **配对是软信号**：`planning::merge_page_signal_patch` 只在模型没给 `preferred_assets` 时兜底，
  页面最终可能选一个不带图的版式，图片被静默丢掉；
- **只有 spotlight 能显示**：其他 17 种版式即使有图也渲染不出来，用户没有「把这幅图放到这一页」的入口；
- **生成后没有入口**：第三步的「图片素材」组只在 spotlight 出现，且是裸引用输入框；
- **图注被覆盖**：配对结果会 `update_media_asset_caption_only` 回写素材库，用户写的图注会被改；
- **失败是静默的**：模型/网络失败只丢这一张图，界面上看不到。

## 3. 产品交互

### 3.1 第一步：素材库只负责素材

- 保留「添加素材 / 拖入 / 删除 / 缩略图」；图注仍可在第一步编辑。
- 上传时的多模态图注保留（用于识别），但它**不再代表位置**；可加开关「导入时自动生成图注」。
- 底部说明从「素材生成时自动参与图文匹配。」改为
  **「素材只进入素材库；生成后在第三步按页插入。」**
- 删除素材时，如果它已被某页使用，先提示「该素材用于 N 页，删除后这些页会显示缺图占位」，
  不自动改写牌组（P1）。

### 3.2 第三步：两个插入入口

**A. 按页插入（主入口）**

- 左栏每一页悬停时多一个「插入素材」图标按钮（垃圾桶旁边），点击后打开素材选择框，
  目标页就是这一行；页行副标题在有素材时显示 `· 2 张图`。
- 右栏当前页的「页面素材」区（所有版式都显示）：
  - 已有素材的缩略图横排，每张可删除、左移/右移、编辑图注；
  - 「添加素材」按钮打开同一个选择框；
  - `media` 页另有「并列 / 主图+缩略」切换和「拆成 N 页」。

**B. 素材库选择框（页码在这里指定）**

- 顶部：目标页下拉，列出 `P1 · 封面`、`P2 · 目录`、`P3 · 标题…`，当前页预选；
  封面/目录/结尾暂不可选（灰掉并说明），图表页只能「在下一页新建」（P2 再支持封面图）。
- 中部：项目内所有图片的缩略图 + 文件名 + 图注；可多选。
  每张图角上标「已用于 P3 / P7」，避免重复放置的困惑。
- 底部：插入方式
  - 目标页是 `media`：**追加到本页**（默认）；
  - 目标页是 `spotlight`：**追加到本页图集（保持聚焦）** 或 **转为图文页**；
  - 目标页是简单文字页（`feature_grid` / `section_list` / `focus_example` / `center_grid` /
    `timeline` / `step_flow` / `process` / `issue_stack` / `split_layers`，且结构 ≤ 4 条）：
    **转换本页（推荐）** 或 **在下一页新建图文页**；
  - 目标页是结构化页（`chart_focus` / `compare` / `swot`）或用户想保留原页：
    **在下一页新建图文页（推荐）**；
  - 图表页 / 封面 / 目录 / 结尾：只允许「在下一页新建图文页」（图表页若插在本页会丢图）。
- 一次最多 6 张；超过时提示「最多 6 张，可插入后再拆页」。

**C. 界面草图**

```
┌ 幻灯片 ────────┐ ┌ 预览 ───────────────────┐ ┌ 编辑 ──────────────┐
│ 1 封面          │ │                          │ │ 类型：图文          │
│ 2 目录          │ │        [ 幻灯片 ]         │ │ 页面素材            │
│ 3 总体架构 ·2张 │ │                          │ │ ┌──┐┌──┐ + 添加素材 │
│ 4 实施路径  [＋]│ │                          │ │ │图││图│  [并列][主图]│
│ 5 结束          │ │                          │ │ └──┘└──┘  [拆成 2 页]│
└────────────────┘ └──────────────────────────┘ └────────────────────┘
```

```
素材选择框（目标页 = P4 实施路径）
┌─────────────────────────────────────────────────────────────┐
│ 插入素材 — 目标页 [P4 · 实施路径 ▾]                          │
│ ┌─────┐ ┌─────┐ ┌─────┐ ┌─────┐                             │
│ │ 图1 │ │ 图2 │ │ 图3 │ │ 图4 │   已用于 P3 / 未使用 …       │
│ └─────┘ └─────┘ └─────┘ └─────┘                             │
│ 插入方式：(•) 转换本页（4 张卡片 → 4 条要点） ( ) 下一页新建  │
│                                        [取消] [插入 2 张]     │
└─────────────────────────────────────────────────────────────┘
```

### 3.3 页码规则

- 页面显示第几页，就是牌组里的第几张：`deck` 下标 + 1，封面算第 1 页。
- 素材挂在 `slide.media_items` 上，不单独存页码表。插页/删页/移动页时素材跟着页走。
- 素材库选择框里的页码只是「插入到哪一页」的选择器，不是素材的永久属性。
- 同一张素材可以出现在多页（logo、复用图）；同一页内按引用去重。

### 3.4 插到非图文页

转换是**有损**的，必须让用户先知道：

- 转换本页：保留 `title / subtitle / note / footer / section / label / label_tone / aspect_ratio`，
  把原有结构尽量收成 4 条以内要点（见 §7.2），其余结构丢弃；
  对话框里写明「将把本页从『四宫格』改为『图文』，4 张卡片会转为 4 条要点」。
- 在下一页新建图文页（结构化页的默认做法）：原页一字不动；新页复制 `section / label / label_tone /
  aspect_ratio / title`，标题相同便于连续讲解，用户可改。
- 不提供「静默转换」：任何转换都要经过这个对话框。
- 为什么不做「任意版式旁边加一栏图」：18 个版式的正文都按整宽设计，统一缩窄要逐个改、逐个目检，
  风险远大于先做一个专用图文页。先用 `media` 承接；如果实践里发现「必须保留原卡片结构」，
  P2 再评估通用侧栏（`main.typ` 包一层 grid，左侧原版式、右侧图片）。

### 3.5 一页多图：先选文字位置，再按张数排图

`media_layout` 决定文字与图片的相对位置，图片区再按张数自动选构图：

| `media_layout` | 文字位置 | 图片区 |
|---|---|---|
| `auto` | 有要点 → 同 `right`；无要点 → `gallery` | 按张数 |
| `right` | 左 | 右 7/12，整高 |
| `left` | 右 | 左 7/12，整高 |
| `top` | 上（要点横排） | 下全宽 |
| `bottom` | 下（要点横排） | 上全宽 |
| `gallery` | 不显示要点 | 占满整页 |
| `feature` | 同 `right`/`left` | 主图 + 下方缩略条 |

图片区按张数选构图（所有模式共用）：

| 张数 | 构图 |
|---|---|
| 1 | 整幅大图（hero），居中 `contain`，图注在下 |
| 2 | 左右两列等分，图注各自在下 |
| 3 | 左 1 大（约 2/3 宽）+ 右 2 上下堆叠 |
| 4 | 2×2 四宫格 |
| 5–6 | 3×2 六宫格；5 张时最后一格留白或放“+N” |

- `auto` 的默认：无要点 → `gallery`；有要点且 1–4 张 → `right`；5 张以上 → `feature`。
- 所有模式都是**静态**的，不做页内轮播 / 自动切换；演示时按页翻。
- 拆页（§3.5 续）：第 1 页保留原文字和第一张图；后续页只放图，复制标题、章节、标签和比例，
  清空 `note / footer / points`；`active` 落在第 1 页。图注各页随图。
- 拆页后如果标题相同，列表里靠页码区分；不额外加 `1/N` 字段（P2 再考虑分页标记）。

### 3.6 图注

- 插入时把素材库当前 `caption` 复制进 `media_items[i].caption`；没有图注就用原文件名的去扩展名。
- 页面里的图注只属于这一页：改它**不回写素材库**（避免旧版「配对结果覆盖图注」的问题）。
- 图注为空时不画图注；图注过长由 `fit-height` 收，仍溢出则走上报机制。

### 3.7 素材缺失

- `media:<id>` 指向的文件被删/素材库行被删：Typst 显示「图片缺失：media:12」占位，
  导出报告列出页号与引用，不整份失败。
- 删除素材时提示使用页数（见 §3.1），但**不自动**从牌组里删引用，避免静默改动用户内容。

## 4. 数据模型

### 4.1 蓝图字段

`crates/huanshu-core/src/types.rs`：

```rust
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct MediaItem {
    /// `media:<id>`、`figure/x.png`、`/figure/x.png` 或 `x.png`，与校验集合同一套写法。
    pub reference: String,
    /// 页面内图注；空/缺省 = 不显示。插入时从素材库复制，之后与素材库解耦。
    #[serde(default)]
    pub caption: Option<String>,
}

// SlideBlueprint 新增
#[serde(default)]
pub media_layout: Option<String>,   // auto | right | left | top | bottom | gallery | feature
#[serde(default)]
pub media_items: Vec<MediaItem>,
```

- `iter_images()` 追加 `media_items` 的引用；校验、导出缺图统计都走它。
- `SlideKind::ALL` / `as_str()` 增加 `Media`（`"media"`，中文「图文」）；放在 `Spotlight` 之后。
- `SlideKind` 反序列化仍是未知 kind → `Cover`；旧牌组不受影响。

### 4.2 版式契约

`editor_schema.rs`：

- `KindEntry { kind: "media", label: "图文", icon: "i-carbon:image", desc: "文字 + 多图的多种布局，按张数自动排图" }`
- 字段：`kind, section, label, label_tone, title, subtitle, note, points, media_layout,
  media_items, placeholder, footer`
- `simple_fields` 新增 `media_layout`（`select`，选项见下）；
  `editor_schema.rs` 另加
  `pub const MEDIA_LAYOUTS: &[&str] = &["auto", "right", "left", "top", "bottom", "gallery", "feature"];`，
  下拉、normalize、validate 共用，不各写一份。
- `list_sections("media")`：
  - `points`：与 `chart_focus` 的「解读要点」同定义（`title` / `body`）；
  - `media_items`：`reference`（text）、`caption`（text）；`new_item = {"reference":"", "caption":""}`。
- `defaults`：`label:"图文"`、`label_tone:"blue"`、`title:"图文页"`、`media_layout:"auto"`、
  `media_items:[]`、`points:[...]`、`placeholder:"还没有插入素材"`。
- `slide_contract::list_schema` 的 `required_keys` 加 `"media_items" => &["reference"]`。
- `SHARED_TEMPLATE_FIELDS` 加 `media_items`、`media_layout`（换版式时保留手动插图）。

**加一个 `SlideKind` 会强制你改的地方**（漏一处就编译/测试红）：

- `types.rs`：`SlideKind` 枚举、`ALL`、`as_str`；
- `types.rs` / `normalize.rs` / `planning.rs` / `tests/generation_events.rs`：所有
  `SlideBlueprint { .. }` 字面量补 `media_layout: None, media_items: Vec::new()`；
- `generator/utils.rs`：`normalize_blueprint_value` 的 `match expected_kind`（加 `Media => {}`）；
- `generator/normalize.rs`：`apply_component_defaults` 的 `match slide.kind`（加 `Media => { ... }`）；
- `editor_schema.rs`：`KIND` 条目、`list_sections`、`simple_fields`、`defaults`；
- `tests/fixtures/editor-schema.json` 快照；
- `slide-typst`：`main.typ`、`TEMPLATES`、`SUPPORTED_KINDS`、`assets.rs::IMAGE_KINDS`、fixture；
- `README.md` / `CLAUDE.md` 的「18 种版式」改成 19，并在版式表里加一行。

### 4.3 旧数据

- `spotlight` 的 `image` / `images` 原样保留、原样渲染；旧牌组打开、导出都不变。
- 旧的 `preferred_assets` 字段保留（反序列化用），但生成不再写它。
- 没有数据库迁移：`media_items` 只存在牌组 JSON 里，`.keynn` 导出/导入自动携带。

## 5. 渲染

### 5.1 新模板 `crates/slide-typst/typst/layouts/media.typ`

以 `chart-focus.typ` 的骨架为准：

- `content-page` 出标题/副标题/页脚；
- 有 `note`：用 `note-bar` 放在正文下方（与 `feature_grid` 的说明条一致），不挤占图片区；
- 先解析 `media_layout`（`auto`：无要点 → `gallery`，有要点且 1–4 张 → `right`，5 张以上 → `feature`）；
- 三种文字位置：`right`（文字左 5/12、图右 7/12）、`left`（图左 7/12、文字右 5/12）、
  `top` / `bottom`（文字横排在上/下，图占剩余整宽）；`gallery` 不画要点；`feature` 同 right/left；
- 图片区按张数构图：
  - 1 张：整幅 hero；
  - 2 张：左右等分两列；
  - 3 张：左 1 大（约 2/3）+ 右 2 上下堆叠；
  - 4 张：2×2 四宫格；
  - 5–6 张：3×2 六宫格；
- 每个格子：`contain`（不裁剪、不放大超过原始像素）、图注在下（`ctx.ty.caption` / `th.muted`）；
- 缺图：`placeholder(ctx, w, h, "图片缺失", detail: reference)`；
- 空 `media_items`：整块占位显示 `slide.placeholder` 或「还没有插入素材」；
- 32:9 / 48:9：文字列收窄、图片区列数增加（3–4 列），仍用 `fit-height`；
- 溢出走现有 `<slide-overflow>`，不新增机制。

把 `spotlight.typ` 里的 `contained` / `placeholder` / 分格逻辑放进 `typst/lib/components.typ`
（推荐，避免再登记一个模板文件）；`media.typ` 与 `spotlight.typ` 共用，避免两份实现。

### 5.2 注册

- `main.typ`：import + `layouts.media`。
- `src/lib.rs`：`TEMPLATES` 加 `/layouts/media.typ`，`SUPPORTED_KINDS` 加 `"media"`。
- `src/assets.rs`：`IMAGE_KINDS` 加 `"media"`；`image_refs` 追加
  `slide.media_items[].reference`（继续保留 `image` / `images` 以兼容 spotlight）。
- `typst/lib/base.typ` 的 `load-skip-keys` 加 `"media_items"`：图注不是正文，不能把它们算进字号系数。
- `tests/fixtures/all-layout-blueprints.json` 加一页 `media`；另加 `tests/fixtures/media.json`
  （1 / 2 / 3 / 6 张、缺图、feature）供 `render_fixture` 目检。

### 5.3 导出 / 缩略图 / 演示

- 三者都走同一份 Typst 编译，无需分别改；`export_assets` 已按引用映射文件，`media:` 自动可用。
- `prepare` 的 `missing_assets` 会按页报缺图；导出弹窗已有展示逻辑。
- 没有页内动画；`present.rs` 不需要动。

## 6. 生成链路：删除自动配对

### 6.1 删除 Phase 1b

`services/generation.rs`：

- 删除 `run_pipeline` 里 Phase 1b 整段（`media_assets` 判断、`match_media_to_pages` 调用、
  `00-media-match.json`、`summarize_placements` 日志、`apply_placement_captions`、`assets.set_placements`）；
- 删除 `summarize_placements`、`apply_placement_captions`、`app_media_dir`（确认无其他调用）；
- `load_asset_catalog` 保留：仍然要给 `validate_blueprints` 提供合法引用集合。

### 6.2 清掉提示词里的素材

- `generator/slides.rs`：删 `prompt_section_for` 的 `asset_section` 与
  「Only spotlight supports image/images…」那条规则；`repair_slide` 不再附素材目录。
- `generator/planning.rs`：
  - enrich 提示词删 `preferred_assets` 字段与相关规则；
  - `merge_page_signal_patch` 不再从 patch / placements 取 `preferred_assets`，强制清空；
    该函数不再需要 `&AssetCatalog` 参数，调用点一起改；
  - 删除 `normalize_preferred_assets` 与对应测试。
- `generator/normalize.rs` 的 `ensure_image_from_page_plan` 保留（旧牌组/手动路径仍可用），
  但因为 `preferred_assets` 恒空，生成时是 no-op。
- `generator/layout_rules.rs` / `layout_scoring.rs` 不删 `spotlight` 规则：
  `preferred_assets` 为空时它自然不会入选；第三步手动换版式仍可用。
- 删除 `generator/media_match.rs` 与 `generator/mod.rs` 的 `pub mod media_match;`。
- `generator/slides.rs`：`generate_one_slide_inner` 与 `repair_slide` 的 `assets` 参数只用来拼素材提示词，
  删掉提示词后一并删参数（调用点同步改）；流水线外层做规范化/校验的 `AssetCatalog` 保留，不要一起删。

### 6.3 `AssetCatalog` 简化（顺带修一个上限 bug）

现在 `AssetCatalog::collect` 只把前 24 张素材库图片放进 `refs`，第 25 张起会被校验判成
「缺图」。删掉提示词后不再需要这个上限：

- `refs` 收全部素材库图片（以及 `figure/`、`public/` 全部文件）；
- 删除 `entries`、`AssetEntry`、`aspect_label`、`MAX_MEDIA_ENTRIES`、`MAX_FILE_ENTRIES`、
  `placements`、`MediaPlacement`、`set_placements`、`placements_for`、`prompt_section*`；
- `AssetCatalog` 只剩「合法引用集合」这一个职责；`contains` / `refs` 不变；
- 单测改成「第 25 张也在 refs 里」的回归测试。

### 6.4 导入图注

- `services/media.rs::import_media_asset` 的多模态图注保留，作为素材库的初始描述；
  它只写 `media_assets.caption`，不再有任何「位置」含义。
- 设置页仍保留多模态模型配置；可加开关「导入时自动生成图注」（P1）。

### 6.5 重试与重新生成

- **单页重试**：目标页若已有 `media_items`，在第二步的重试入口直接拦下，提示
  「该页有手动插入的素材，重试会丢失；请先在第三步移除素材，或整副重新生成」（P0）。
  P1 再做「重试后保留 media_items 并转成图文页」。
- **页数已变化**：第三步插入图文页后 `deck.len() != page_plans.len() + 3`，
  `plan_page_retry` 现在会报「整副幻灯片尚未组装完成」；改成更准确的
  「牌组页数已变化（可能插入/删除了页面），请整副重新生成或先还原页数」。
  这也是现有「新建幻灯片」就有的限制，媒体插入只是让它更常见。
- **整副重新生成**：牌组里任一页有 `media_items` 时，在开始生成前弹确认
  「重新生成会替换当前牌组，已插入的 N 张素材会丢失」。P2 再研究按内容页序号保留。

## 7. 编辑器与 core

### 7.1 新模块 `crates/huanshu-core/src/media_placement.rs`

纯函数、可单测；界面不写规则。

```rust
pub enum MediaInsertMode {
    Append,      // 目标页已是 media：追加；spotlight：追加到 images
    Convert,     // 把目标页转成 media，保留可迁移文字
    NewPageAfter // 在目标页后插一张新的 media 页
}

/// 调用方（界面）把素材库的一条记录归一成这两个字段；图注已按 §3.6 回退过文件名。
pub struct MediaItemInput {
    pub reference: String,
    pub caption: Option<String>,
}

pub struct MediaAttachReport {
    pub mode: MediaInsertMode,
    pub page: usize,          // 操作后应停在哪一页
    pub converted: bool,
    pub dropped: Vec<String>, // 转换时丢弃的结构，用于提示
    pub skipped: Vec<String>, // 重复 / 无效引用
}

pub fn attach_media(
    schema: &EditorSchema,
    deck: &[Value],
    page: usize,
    items: &[MediaItemInput],
    mode: MediaInsertMode,
) -> Result<(DeckEdit, MediaAttachReport), String>;

pub fn remove_media(deck: &[Value], page: usize, index: usize) -> Option<DeckEdit>;
pub fn move_media(deck: &[Value], page: usize, index: usize, dir: i64) -> Option<DeckEdit>;
pub fn split_media_pages(deck: &[Value], page: usize) -> Option<DeckEdit>;

/// `media:<id>`（或任意引用）出现在哪些页（0-based），用于选择框的「已用于 P3」与删除提示。
pub fn media_usage(deck: &[Value], reference: &str) -> Vec<usize>;
```

规则：

- `page` 越界、封面/目录/结尾、`chart_focus` 转换 → `Err` 或只允许 `NewPageAfter`；
- 同页按 `reference` 去重；单页最多 6 张；
- `Append` 到 `spotlight` 时写 `images`（保持旧版式），不转 kind；
- `Append` 到 `media` 时写 `media_items`，`media_layout` 缺省 `auto`；
- `NewPageAfter`：用 `editor_schema` 的 `create_kind_blueprint("media", Some(source))` 生成新页，
  复制 `section` / `label` / `label_tone` / `aspect_ratio` / `title`，插入到 `page + 1`，`active = page + 1`；
- `Convert`：调用 §7.2 的 `convert_to_media`；
- `split_media_pages`：见 §3.5；第一页替换原页，后续页插入。

### 7.2 转换规则（`convert_to_media`）

保留：`title / subtitle / note / footer / section / label / label_tone / aspect_ratio / placeholder`。
收集要点（最多 4 条，超出记入 `dropped`）：

| 原 kind | 转换来源 |
|---|---|
| 任意 | 已有 `points` 直接用 |
| `feature_grid` / `section_intro` / `issue_stack` / `outcome_grid` | `cards[].title` + `body`（没有 body 用 `items` 以「；」连接） |
| `spotlight` | `panels[].title` + `body/items`；`image/images` 迁入 `media_items` |
| `split_layers` | `left_items[].title` + `body`；`layers` 作为补充 |
| `section_list` | `list_items[].title` + `body` |
| `focus_example` | `points` / `example_title` + `example_body` |
| `center_grid` | `center_items[].title` + `desc` |
| `timeline` | `timeline_events[].title` + `body`（`date` 放 `step`） |
| `step_flow` | `steps[].title` + `body` |
| `process` | `phases[].phase + title`，`steps[].label` 连接 |
| `compare` | 左右 `title` 各一条，`items[].label` 连接 |
| `swot` | 四象限 `title` + `items` 连接 |
| `cover` / `overview` / `closing` / `chart_focus` | 不转换；只能 `NewPageAfter` |

`dropped` 里写明丢弃的顶层字段名（如 `cards`、`compare_data`），对话框用它提示。

### 7.3 第三步 UI（`apps/huanshu-native/src/pages/workflow/step3.rs`）

- 新增状态：`media_picker: Option<MediaPicker>`（目标页、已选引用、模式、错误）。
- `open_media_picker(page, window, cx)`：复用 `window.open_dialog` + `Dialog` 的写法
  （照 `open_kind_picker`），宽约 720px。
- 选择框内容：
  - 目标页 `Select`（GPUI Kit；选项 `P{n} · {title}`，封面/目录/结尾禁用）；
  - 素材网格：`img(PathBuf::from(asset.url))` 缩略图 + 名称 + 「已用于 P…」；
  - 插入方式单选（按目标页动态可用项）；
  - 确认按钮调 `media_placement::attach_media`，成功 `commit(deck, active, true)`，失败留在框内显示错误。
- 页行：`slide_row` 增加「插入素材」按钮（`i-carbon:image-add`，悬停显示），副标题显示 `· N 张图`。
- 右栏：
  - `media` 页渲染专用「页面素材」块（缩略图、删除/左移/右移、图注输入、`media_layout` 切换、拆页按钮）；
  - 其他版式渲染一行「本页素材」+「插入素材」按钮；
  - `spotlight` 保留原「图片素材」组，并在素材条上增加「从素材库添加」入口；
  - 通用 `list_sections` 渲染时跳过 `media_items`、通用 `simple_fields` 跳过 `media_layout`
    （避免和专用块重复；契约/JSON 仍保留这两个字段，高级 JSON 里仍可见）；
- 图注输入走 `input_element("media_items[i].caption")`；增删/移动后 `bump_form` + `init_draft`。
- 所有写入仍只走 `commit_deck`；不新增第二条写库路径。

### 7.4 契约与校验

- `slide_contract` 自动从 schema 生成 `media_items` 数组与 `media_layout` 枚举；无需单独手写。
- `validate.rs`：`media` 页至少一张图？**不阻断**（用户可能先建空页再插图），
  只在 `media_placement` 返回 `Err` 时提示；缺图引用由 `iter_images` + `validate_blueprints` 报。
- `slide_edit::semantic_errors` 增加：`media_items[i].reference` 为空 → 错误；
  `media_layout` 不在枚举 → 契约已报；同页重复引用 → 提示（不阻断）。
- `normalize.rs`：`Media` 的默认修复——去掉空引用、最多 6 张、`media_layout` 缺省 `auto`、
  没有图时 `placeholder` 缺省「还没有插入素材」。

## 8. 实施顺序

### P0（可用的最小闭环）

1. core：`MediaItem` / `media_layout` / `SlideKind::Media` / schema / 契约 / `iter_images`；
2. core：`media_placement.rs` 的 `attach_media`（Append / NewPageAfter / Convert）、`remove_media`、`move_media`；
3. slide-typst：`media.typ`（`auto` + 六种位置 + 1/2/3/4 张构图）+ 注册 + fixture；
4. 第三步：页行「插入素材」、选择框、当前页素材块（删除/排序/图注）；
5. 删 Phase 1b / 提示词素材 / `media_match.rs` / `AssetCatalog` 简化；
6. 第一步文案；单页重试拦截；文档与快照。

### P1

- `feature` 主图+缩略模式；
- 「拆成 N 页」；
- 「转换本页」对话框的丢弃提示与预览；
- 素材删除的「用于 N 页」提示；
- 导入图注开关；
- 单页重试保留素材。

### P2

- 封面图 / 目录图；
- 每张图的 `fit`（contain / cover）与画框；
- 显式的「AI 推荐配图」按钮（只给建议，用户确认后才写牌组）；
- 第一步 Markdown 里的 `![图注](media:12)` 源文锚点（按段落归属到页，确定性映射）；
- 整副重新生成时按内容页序号保留手动素材。

## 9. 测试与验收

### core 单测

- `media_placement`：追加去重、6 张上限、删除/移动、`NewPageAfter` 的 `active` 与字段继承、
  `Convert` 对每种可转换 kind 的要点收集、`chart_focus`/封面拒绝、`split_media_pages` 的页数与内容、
  `media_usage` 对 `media_items` / spotlight 的 `image`/`images` 都能统计；
- `slide_contract`：`media` 的 JSON Schema、`media_items` 必填 `reference`、`media_layout` 枚举；
- `editor_schema`：快照更新；`every_listed_field_has_a_form_control`、`form_edits_round_trip` 覆盖新字段；
- `assets`：`media_items` 引用进 `iter_images`；第 25 张素材仍在 `refs`；
- 删除 `media_match` / `placements` 的旧测试。

### slide-typst

- `SUPPORTED_KINDS` / `TEMPLATES` / fixture 覆盖 `media`；
- `assets.rs`：`media_items` 缺图按页上报；`image`/`images` 兼容不变；
- `render_fixture --kinds media --png` 目检：1 / 2 / 3 / 4 张构图、`right`/`left`/`top`/`bottom`/
  `gallery`/`feature` 六种文字位置、六主题、三种比例；
- 全量 `cargo test -p slide-typst` 不回归。

### 原生 / 真机（隔离目录）

```powershell
$env:HUANSHU_HOME = 'E:\huanshu\target\sandbox-home'
cargo run -p huanshu-core --example seed_demo -- $env:HUANSHU_HOME --force
```

人工验收：

1. 无视觉模型也能在第 4 页插入 3 张素材；预览显示 3 张并列，图注正确；
2. 切到「主图+缩略」、改图注、删除一张、左右移动，预览与落库一致；
3. 在第 4 页前插一页：素材仍在原第 4 页（现第 5 页），不跑到别的页；
4. 「拆成 N 页」后连续 N 页各一张，标题/章节正确；
5. 转换一张四宫格页：标题、4 条要点保留，原卡片结构消失，对话框提示与实际一致；
6. 导出 PDF：页数、图片、图注与预览一致；缺图页有占位并在报告里列出；
7. 旧项目（含 spotlight 图片页）打开、预览、导出不变；
8. 生成新牌组：素材库有图也不再自动配图，`00-media-match.json` 不再生成，日志无「图文配对」。

## 10. 风险与待定

- **转换有损**：默认「在下一页新建」而不是转换；转换必须二次确认。
- **图文页与图表页冲突**：图表页转换会丢图表，v1 只允许新建；P2 可做「图表+图片」混合页。
- **整副重新生成丢素材**：P0 只警告；P2 再做保留。
- **超宽比例**：32:9 / 48:9 下「左文右图」容易挤，`media.typ` 按比例把文字列压到 4/12、
  图片列放 8/12 或更多列；需要 fixture 目检。
- **模板数 18 → 19**：README、CLAUDE.md、fixture、`SUPPORTED_KINDS` 的计数一起改；
  不要只加 `.typ` 不登记。
- **`media` 不在 `LAYOUT_RULES`**：它永远不由生成器选择，只由第三步插入；这是有意的。
  `layout_rules` 的「每个可分配 kind 恰好一条规则」测试不受影响。
- **如果坚持页内轮播**：需要单独的「一逻辑页 = 多渲染帧」模型，缩略图、PDF、单页重试、
  `index` 都要改；不建议在本轮做。

### 备选方案：先复用 spotlight，不新增版式

如果希望 1–2 天内验证交互，可以先不新增 `media`：

- 给 `spotlight` 加 `media_items` / `media_layout`，把现有 `image` / `images` 当旧数据兼容；
- `spotlight` 的图片区本来就是「图 + 右侧面板」，多图也已经能平铺；
- 无 `panels` 时让图片占满整宽，加图注与 `feature` 模式即可；
- 插入非 spotlight 页时一样转成 spotlight。

代价：`spotlight` 同时承担「AI 生成的聚焦页」和「用户手动图文页」，编辑器的
「面板 / 要点」语义会混；而且它的侧栏最多 3 个面板，长文字要压缩。
**长期仍建议独立的 `media` 版式**；本稿按独立版式写，复用方案可作为 P0 的降级路径。

## 11. 需要拍板的三件事

1. **版式**：新增独立「图文」`media`（本稿推荐），还是先扩展现有 `spotlight`？
2. **多图「幻灯片方式」**：拆成连续多页（本稿推荐，静态渲染/PDF 一致），
   还是页内自动轮播（要改演示与渲染架构，PDF 无法一致）？
3. **自动配对**：彻底删除（本稿推荐），还是保留为第三步的「AI 建议」按钮
   （只给候选页，用户确认后才写牌组）？

## 12. 实施状态（2026-11-29）

P0 与部分 P1 已按本稿落地（§11 的三个问题都按推荐项执行：独立 `media` 版式、拆页而非页内轮播、
删除自动配对）：

- core：`MediaItem` / `media_layout` / `SlideKind::Media`、`editor_schema` 与契约、`iter_images`、
  `media_placement`（追加 / 转换 / 下一页新建 / 删除 / 移动 / 拆页 / `media_usage` / `media_count`）、
  `plan_page_retry` 拒绝有素材的页、`AssetCatalog` 只做合法引用集合（第 25 张起不再误判缺图）；
- 生成链路：Phase 1b 与 `generator/media_match.rs` 删除，`preferred_assets` 恒空，提示词不再列素材；
- slide-typst：`media.typ` + 注册 + `media.json` fixture（1/2/3/4/5 张、`feature`、缺图、空状态）；
  32:9 / 48:9 图片区改为一行等高铺开；
- 第三步：页行悬停「插入素材」、浮层选择框（目标页 / 多选 / 追加·转换·下一页新建）、「页面素材」块
  （排布、左右移、删除、图注、拆成多页）；转换前写明会丢什么，旧 `spotlight` 也能转；
- 防丢：牌组有 `media_items` 时「开始 AI 生成 / 重新生成全部」先弹确认；
- 文档：`CLAUDE.md`、`README.md`、`CHANGELOG.md`、`docs/native/parity.md` 与快照同步。

真机验证（`HUANSHU_HOME=target/sandbox-home`，debug 构建 + `tools/screenshot.ps1`）：在 `project:1`
插入两张（含坏图 → 占位）、4 张 2×2、拆成 4 页、切 `media_layout` 并 Ctrl+S 落库；`project:2` 把
`feature_grid` 转成图文（4 卡片 → 4 要点 + 1 图）；`--open 1 --export-pdf` 8 页、坏图按页上报。
截图在 `target/verify/shots`（未入库）。

P2 未做：封面图 / 目录图、每张图的 `fit`、整副重新生成时按内容页序号保留素材、Markdown 里的
`media:` 锚点、第三步的「AI 推荐配图」。
