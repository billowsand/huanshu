# 幻灯片：元素层与版式解耦设计

> 状态：P1–P3 完成（v2 渲染、导出、元素编辑器）；P4 按确认延后；P5 清理与回归完成
> 日期：2026-12-01
> 范围：`huanshu-core` / `slide-typst` / `huanshu-native`

---

## 0. 摘要

今天「版式」既是**内容契约**又是**页面几何**：选 `chart_focus` 就只能有「左侧要点 + 右侧图表」，
选 `stat_board` 就只能是「若干大数字」，两者不能同页；换一个版式，旧版式的字段在保存时被静默丢弃。

本设计把一页拆成三层：

| 层 | 职责 | 数量（首版） |
|---|---|---|
| **元素（Element）** | 一类可独立展示的内容块：数据 + 表单 + Typst 渲染器 | 13 |
| **骨架（Frame）** | 只描述页面几何：页头 + 一组带名字的槽位 + 槽位尺寸策略 | 9 |
| **预设（Preset）** | 「骨架 + 默认元素组合」的命名模板，服务新建页、生成候选与重试列表 | 20（沿用旧名） |

一页幻灯片 = 页面字段（标题/副标题/章节号/落点…）+ `layout` + `elements[]`。
元素由骨架的槽位串起来，同一骨架可以放数字、图表、列表、卡片等不同元素；元素不再知道自己在第几页、
由哪个版式渲染，骨架也不再知道具体内容是什么。

**关键决定（建议）**

1. 数据模型升级到 v2，旧牌组**自动无损迁移**；v2 序列化**不再按版式裁剪字段**（这是今天丢内容的根因）。
2. 现有 20 个版式保留为**预设**，不是数据模型的一部分：新建页仍看到熟悉的 20 个名字，插入后可以继续增删元素。
3. 生成端先保持「模型从预设里选」（质量可控），编辑器先开放自由组合；模型直接产出元素组合放到 Phase 4 再评估。
4. 渲染层拆成 `typst/elements/` + `typst/frames/`，并顺手统一今天重复的度量（页头 6 套、胶囊 9 套、卡片框 15 处、页脚 5 套、列数 10 套）。

---

## 1. 现状诊断

### 1.1 数据：一个扁平联合体 + 一张按 kind 的字段表

`SlideBlueprint`（`crates/huanshu-core/src/types.rs:403`）有 41 个字段，所有版式共用同一个 struct；
「哪些字段属于哪种版式」只存在于手写的 `editor_schema.rs`（2686 行）的 `KindEntry.fields` 里。
这张表同时派生四处：

- 序列化投影：`SlideBlueprint::Serialize → slide_contract::project`（`types.rs:394`、`slide_contract.rs:345`）；
- 契约校验：`slide_contract::errors`（编辑器、导出、repair 共用）；
- 生成提示词：`blueprint_schema_hint`（`generator/utils.rs`）；
- 编辑器表单：第三步的 `render_form`。

后果：**只要不把字段写进当前 kind 的 `fields`，写库、导出、事件、预览里它就不存在**。
已存在的死字段：`media.label/label_tone`、`center_grid.takeaway`、`process.takeaway`。

### 1.2 渲染：20 个整页版式，公共部分各写一份

`crates/slide-typst/typst/layouts/` 有 20 个文件、约 3700 行，每个都从页头画到页脚。
盘点出的重复：

| 重复项 | 现状 | 问题 |
|---|---|---|
| 页头（标题+分隔线+副标题） | 6 套度量（content-page / process / spotlight / center_grid / section_intro / cover） | 宽屏 band 只有 content-page 用户有 |
| 标签胶囊、徽章 | 9 处各自写 inset/radius/stroke | 主题差异散落 |
| 卡片框 | 15 个布局各写（左 3px 条 / 上 3px 条 / 无条 / 虚线 / 圆角 0–999） | 同一视觉三种实现 |
| 页脚 | 5 套字号与对齐 | — |
| 列数规则 | 10 套 | 32:9 / 48:9 各自硬编码 |
| 要点行 | `chart-focus.point-row` 与 `media.point-row` 逐字重复 | — |
| 图片占位 / contain | 3 份 + 2 份逐字复制 | — |
| 手写 fit + 溢出上报 | 7 个布局绕过 `fit-height/fit-page` 自己算 | 容易漏 marker |

### 1.3 生成与编辑：kind 就是内容契约

- 布局候选、全局分配、统计、重试、第二步看板、编辑器表单全部按 `kind` 索引；
- 换版式 = `create_kind_blueprint`：新 kind 的 defaults + `SHARED_TEMPLATE_FIELDS` 中目标 fields 允许的字段，
  **其余字段直接丢弃**（`slide_edit.rs:334`）；
- 强制规则（图表页必须 `chart_focus`、带图页必须 `media`、章节页必须 `section_intro`）本质是
  「这种内容只有这一种版式能画」；
- 修复的最后一轮用 `pick_different_kind` 整页换版式，而不是修坏掉的那一块。

### 1.4 四个具体问题（也是这次要解决的）

1. **数字与图表不能同页**：`stat_board` 不画图，`chart_focus` 不画大数字。真想表达「3 个数字 + 1 张图」只能拆两页。
2. **换版式会丢内容**：换 kind 只保留十几个共享字段，`cards`/`stats`/`timeline_events` 等全部消失。
3. **同类视觉反复实现**：见 1.2，改一次主题要改 9–15 处。
4. **表达被 20 个固定组合限制**：模型只能选「整页是一个时间线」或「整页是四象限」，不能选「左边时间线 + 右边三个数字」。

---

## 2. 目标与非目标

### 目标

1. 元素与版式在**数据、渲染、生成、编辑**四个层面都解耦。
2. 同一个骨架可容纳多种元素；一页可以放 1–4 个元素（受槽位约束）。
3. 换骨架/换元素类型**不丢内容**：能迁移的字段自动迁移，不能迁移的显式提示。
4. 保留现有 20 个版式的观感与生成质量；旧牌组打开后逐页等价。
5. 元素的 schema、表单、提示词、校验继续**同源**（今天由 `tests/slide_contract.rs:133` 逐字锁定的那条等式）。

### 非目标（本期不做）

- 自由拖拽、绝对坐标画布（LLM 与响应式都会失控）；
- 跨页母版、跨页元素联动；
- 用户自定义新元素类型（插件式扩展）；
- 元素级动画/交互。

---

## 3. 概念模型

```
一页（Slide）
├─ 页面字段：title / subtitle / section / badge / label / note / footer / takeaway / badges / aspect_ratio
├─ 骨架（layout）：full | split | stack | grid | cover | overview | section_intro | center | closing
└─ 元素（elements[]）
   ├─ 每个元素有 type、slot、自己的数据
   └─ 骨架把槽位切成矩形，按 slot 把元素放进对应矩形
```

三个术语在代码与界面里固定下来：

- **元素**：最小的可展示内容单元。有独立的数据结构、表单、Typst 渲染器，不知道页面其他部分。
- **骨架**：只描述几何与页头。槽位有名字、可接受的元素类型、容量和尺寸权重。
- **预设**：`骨架 + 一组默认元素` 的命名模板（如「时间线」「数字看板」）。预设只用于**新建**与**生成候选**，
  不存进牌组；存进牌组的是它展开后的 `layout + elements`。

---

## 4. 数据模型 v2

### 4.1 页面 JSON

```json
{
  "schema": 2,
  "layout": "split",
  "title": "为什么押注比民调更准",
  "subtitle": "把「说话」变成「下注」",
  "section": "03",
  "takeaway": "说话不要钱，下注要钱。",
  "footer": "数据据公开报道整理。",
  "aspect_ratio": "ratio_16x9",
  "elements": [
    {
      "type": "list",
      "slot": "side",
      "variant": "bullets",
      "title": "三个判断",
      "items": [
        { "title": "市场比民调更诚实", "body": "真金白银的定价会挤出噪音。" },
        { "title": "越临近事件越准", "body": "信息在最后一周集中兑现。" }
      ]
    },
    {
      "type": "chart",
      "slot": "main",
      "chart": {
        "type": "bar",
        "title": "各平台预测准确率",
        "data": [{ "platform": "市场", "score": 92 }],
        "encoding": { "x": "platform", "y": "score" },
        "source": "user_input"
      }
    }
  ]
}
```

### 4.2 字段约定

| 字段 | 说明 |
|---|---|
| `schema` | 页面格式版本，v2 写 2；缺省视为 1（旧数据） |
| `layout` | 骨架 id；旧数据里对应字段是 `kind`，迁移时映射 |
| `title` … `badges` | 页面级字段，所有骨架可用；骨架决定渲染哪些 |
| `elements[]` | 元素数组，顺序即同槽位内的堆叠顺序 |
| 元素 `type` | 元素类型 id（见 §5） |
| 元素 `slot` | 目标槽位；缺省时由骨架按顺序分配 |
| 元素其余字段 | 由该元素类型定义 |

> **不再有 `kind` 字段**。迁移期读取时同时接受 `kind`（v1）与 `layout`（v2）；
> 写出只写 `layout` + `elements` + 页面字段。

### 4.3 Rust 表示

元素用**带标签的枚举**，每种类型有自己的 payload；不回到「一个扁平 struct 装所有字段」的老路：

```rust
pub struct Slide {
    pub schema: u8,                 // 2
    pub layout: SlideLayout,        // full | split | stack | grid | cover | …
    pub title: String,
    pub subtitle: Option<String>,
    pub section: Option<String>,
    // … 页面字段
    pub elements: Vec<SlideElement>,
}

#[serde(tag = "type", rename_all = "snake_case")]
pub enum SlideElement {
    Stats  { #[serde(default)] slot: SlotId, stats: Vec<StatItem>, columns: Option<u8> },
    Chart  { #[serde(default)] slot: SlotId, chart: ChartSpec, caption: Option<String> },
    Media  { #[serde(default)] slot: SlotId, media_items: Vec<MediaItem>, media_layout: Option<String> },
    Cards  { #[serde(default)] slot: SlotId, variant: CardsVariant, cards: Vec<GridCard> },
    List   { #[serde(default)] slot: SlotId, variant: ListVariant, title: Option<String>, items: Vec<ListItem> },
    Timeline { #[serde(default)] slot: SlotId, events: Vec<TimelineEvent> },
    Steps  { #[serde(default)] slot: SlotId, direction: Option<String>, steps: Vec<StepItem> },
    Phases { #[serde(default)] slot: SlotId, phases: Vec<PhaseItem> },
    Compare { #[serde(default)] slot: SlotId, compare: CompareData },
    Swot   { #[serde(default)] slot: SlotId, swot: SwotData },
    Layers { #[serde(default)] slot: SlotId, title: Option<String>, layers: Vec<LayerItem> },
    Panels { #[serde(default)] slot: SlotId, panels: Vec<SpotlightPanel> },
    Example { #[serde(default)] slot: SlotId, title: Option<String>, body: Option<String>, ranking: Vec<RankingItem> },
}
```

`slot` 缺省为 `main`；用字符串而不是枚举：骨架可能新增槽位，旧元素落到 `main` 即可，不必为每个槽位改枚举。

### 4.4 迁移前后对比（同一页 `chart_focus`）

v1：

```json
{
  "kind": "chart_focus",
  "section": "03",
  "title": "为什么押注比民调更准",
  "subtitle": "把「说话」变成「下注」",
  "points": [
    { "title": "市场比民调更诚实", "body": "真金白银的定价会挤出噪音。" },
    { "title": "越临近事件越准", "body": "信息在最后一周集中兑现。" }
  ],
  "chart": { "type": "bar", "title": "各平台预测准确率", "data": [], "encoding": {} },
  "footer": "数据据公开报道整理。",
  "takeaway": "说话不要钱，下注要钱。"
}
```

v2：

```json
{
  "schema": 2,
  "layout": "split",
  "section": "03",
  "title": "为什么押注比民调更准",
  "subtitle": "把「说话」变成「下注」",
  "footer": "数据据公开报道整理。",
  "takeaway": "说话不要钱，下注要钱。",
  "elements": [
    { "type": "list", "slot": "side", "variant": "bullets", "items": [ "…" ] },
    { "type": "chart", "slot": "main", "chart": { "…": "…" } }
  ]
}
```

### 4.5 结构页

`cover` / `closing` / `overview` / `section_intro` 保留为**结构骨架**：页头/装饰由骨架自绘，
页面字段承担标题、副标题、标签、说明；内容部分仍用元素表达：

| 旧 kind | 新骨架 | 元素 |
|---|---|---|
| cover | `cover` | 无（标题/副标题/徽章是页面字段） |
| closing | `closing` | 无 |
| overview | `overview` | `cards`（variant=`agenda`，来自 `overview_items`） |
| section_intro | `section_intro` | `cards`（variant=`agenda`，来自 `cards`） |

### 4.6 不变量

1. **元素容器不参与版式投影**：v2 的序列化只做「按元素类型校验」，不做「按版式删字段」。
   换骨架时元素数据原样保留。
2. **页面字段对所有骨架通用**；骨架可以选择不渲染某个字段，但不能让它在序列化时消失。
3. 元素顺序稳定；同槽位内按数组顺序堆叠。
4. 缺失/未知元素类型**保留原始 JSON**，渲染成占位块（见 §11.4）。

---

## 5. 元素层

### 5.1 元素类型（首版 13 个）

| id | 中文 | 视觉 | 主要数据 | 数量 | 典型槽位 |
|---|---|---|---|---|---|
| `stats` | 数字看板 | KPI 磁贴 / 数字列 | `stats[]`：value/unit/label/note/tone/icon | 1–6 | full / stack.top / grid |
| `chart` | 图表 | 图表卡 + 来源角标 | `chart`（ChartSpec）+ `caption?` | 1 | full / split.main / stack.main |
| `media` | 图片组 | 1–6 张，构图可选 | `media_items[]` + `layout` | 1–6 图 | full / split.main / grid |
| `cards` | 卡片集合 | 网格 / 堆叠 / 编号 / 成果 / 图标磁贴 | `cards[]` + `variant` | 2–8 | full / split.main / stack.main / grid |
| `list` | 文字列表 | 要点 / 编号 / 排名 | `title?` + `items[]` | 2–8 | split.side / full / stack.top |
| `timeline` | 时间线 | 横向轴 + 事件卡 | `events[]` | 3–8 | full |
| `steps` | 步骤流 | 横/纵步骤条 | `steps[]` + `direction` | 2–6 | full |
| `phases` | 阶段流程 | 阶段列 + 子步骤 | `phases[]` | 2–4 | full |
| `compare` | 对照 | 双栏 + 中轴 | `compare_data` | 1 | full |
| `swot` | 四象限 | 2×2 | `swot_data` | 1 | full |
| `layers` | 分层板 | 层条 + 箭头 | `title?` + `layers[]` | 2–6 | split.main |
| `panels` | 面板列 | text/flow/matrix/steps 面板 | `panels[]` | 1–3 | split.side |
| `example` | 例证板 | 例证正文 + 排名列表 | `title/body` + `ranking[]` | 1 | split.side |

> `cards` 的 variant：`grid`（特性卡）、`outcome`（成果卡）、`agenda`（编号议程卡）、`stack`（问题堆叠卡）、
> `icon`（图标磁贴）。variant 只改变视觉，item 结构统一
> （title/subtitle/body/items/tag/tone/icon/conclusion/risk/footer；`agenda` 另用 `number`/`desc`）。
>
> `list` 的 variant：`bullets`、`numbered`、`ranking`。
>
> 大字主张（`center_grid` 的居中标题）不做成元素，它是页面标题的一种骨架呈现（`center` 骨架）。

### 5.2 每个元素的契约

一个元素类型必须同时提供以下六项，缺一不可：

1. **数据结构**（Rust 侧的类型 + serde）；
2. **JSON Schema**（由同一张字段表生成，供校验/提示词/表单共用）；
3. **编辑器表单**（简单字段 + 列表区 + 对象区，沿用现有 `EditorField` / `ListSectionDef` 机制）；
4. **Typst 渲染器**（`typst/elements/<type>.typ`，签名见 §8.2）；
5. **默认内容与容量**（`default`、`min_items`、`max_items`、宽屏倍数）；
6. **生成提示**（何时用它、条目怎么写、哪些字段必填）。

元素自身不读页面字段（标题、页脚、章节号由骨架负责），只读自己的数据；需要显示的小标题放在元素自己的 `title` 里。

### 5.3 组合示例（这次要解锁的表达）

| 想表达 | 骨架 | 元素 |
|---|---|---|
| 3 个关键数字 + 1 张趋势图 | `stack` | `stats`（top）+ `chart`（main） |
| 图表 + 右侧三条解读 | `split` | `chart`（main）+ `list`（side） |
| 3 个数字 + 右侧说明列表 | `split` | `stats`（main）+ `list`（side） |
| 左侧时间线 + 右侧三个数字 | `split` | `timeline`（main）+ `stats`（side，竖排） |
| 图片 + 数字 + 说明 | `stack` | `media`（top）+ `stats` + `list`（main 内堆叠） |
| 一句主张 + 四个图标磁贴 | `center` | `cards`（`icon`） |
| 2×2 四个小图表 | `grid` | `chart` × 4 |

---

## 6. 骨架层

### 6.1 骨架表

| id | 槽位 | 尺寸策略 | 适用 |
|---|---|---|---|
| `full` | `main` ×1 | 占满正文区 | 单元素整页（时间线、流程、四象限、单图表） |
| `split` | `main` + `side`，`side` 可在左/右 | 按元素类型分配：chart/media 主区 7/12，list/stats 侧栏 5/12；两侧都是 list 时 1:1 | 图表+解读、图片+说明、时间线+数字 |
| `stack` | `top` + `main` | top 高度按元素类型固定：stats 0.28、media 0.4、list 0.35；其余给 main | 数字+图表 |
| `grid` | `cell` ×2–6 | 等分；列数按宽高比与元素数（16:9 2 列、32:9 3 列、48:9 4 列） | 多个同权小元素 |
| `cover` | 无（固定） | 标题居中/宽屏左右分栏 | 封面 |
| `overview` | `main` ×1 | 固定页头 + 议程卡 | 目录 |
| `section_intro` | `main` ×1 | 左导览板 + 右议程卡 | 章节导览 |
| `center` | `main` ×1 | 居中大字主张（页面标题/强调行）+ 下方磁贴 | 中心网格 |
| `closing` | 无（固定） | 居中 | 结尾 |

```
split                      stack                    grid
┌──────────────┬────────┐  ┌──────────────────────┐  ┌────────┬────────┐
│              │        │  │        top           │  │ cell 1 │ cell 2 │
│     main     │  side  │  ├──────────────────────┤  ├────────┼────────┤
│              │        │  │        main          │  │ cell 3 │ cell 4 │
└──────────────┴────────┘  └──────────────────────┘  └────────┴────────┘
```

> `split` 与 `stack` 的 `top/side` 里也可以再堆叠多个元素（容量 2），骨架按数组顺序纵向排。

### 6.2 槽位契约

```rust
pub struct SlotDef {
    pub id: &'static str,          // main / side / top / cell
    pub accept: &'static [ElementTypeId], // 空 = 任意内容元素
    pub max_elements: usize,       // 通常 1，top/side 可 2
    pub weight: f32,               // 默认尺寸占比；按元素类型可被覆盖
}
```

- 放置不合法（类型不在 accept、超过容量）由编辑器即时提示、由契约校验拦截；
- 骨架不认识某个 slot 时，元素落到 `main` 并给出提示（不丢数据）；
- 骨架按**元素类型**决定尺寸，不要求用户调比例；`ratio` 字段留到 P2 再加。

### 6.3 宽屏策略

- 骨架统一响应三档比例：`16:9` / `32:9` / `48:9`；
- 32:9 / 48:9 的页头默认走 `wide-header` 通栏（今天只有 content-page 用户享受）；
- `split` 在宽屏把主区放宽到 3/4；`grid` 列数按 2/3/4 递增；
- 元素数量上限按 `AspectRatio::card_limit` / `sequence_limit` 的现有规则放宽（不另写一套）。

---

## 7. 预设层

### 7.1 旧版式 → 预设映射

| 预设（旧 kind） | 骨架 | 元素 | 备注 |
|---|---|---|---|
| cover | `cover` | — | 标题/副标题/徽章是页面字段 |
| closing | `closing` | — | 同上 |
| overview | `overview` | `cards(agenda)` ← overview_items | |
| section_intro | `section_intro` | `cards(agenda)` ← cards | |
| feature_grid | `full` | `cards(grid)` | |
| outcome_grid | `full` | `cards(outcome)` | |
| issue_stack | `full` | `cards(stack)` | 卡片 items 作为关键词胶囊 |
| section_list | `full` | `list(numbered)` | step 作为编号章 |
| center_grid | `center` | `cards(icon)` | 居中大字 + 磁贴 |
| focus_example | `split` | `list(bullets)` + `example` | |
| split_layers | `split` | `list(numbered)` + `layers` | 左说明卡 + 右分层板 |
| timeline | `full` | `timeline` | |
| step_flow | `full` | `steps` | |
| process | `full` | `phases` | |
| compare | `full` | `compare` | |
| swot | `full` | `swot` | |
| chart_focus | `split` | `list(bullets)` + `chart` | |
| stat_board | `full` | `stats` | |
| spotlight | `split` | `media` + `panels` | |
| media | `split` / `stack` / `full` | `media` + `list?` | 按 `media_layout` 决定骨架 |

### 7.2 预设的职责

- 新建页的「版式」选择器仍列 20 项（图标、中文名、说明不变），选中后展开成 `layout + elements`；
- 生成链路的候选、全局分配、单页重试仍以预设置为单位（统计口径不变）；
- 预设置于 `huanshu-core` 的一张表里，**不是牌组数据**；牌组里只有展开结果。

### 7.3 新增组合的路径

- 想加一个固定组合：在预设表加一行（骨架 + 元素 + 默认数据）；
- 想加一个新视觉：写一个元素 + 登记，所有接受它的骨架立刻可用；
- 想加一种页面几何：写一个骨架，所有元素立刻可用。

这就是这次解耦要换来的扩展方式。

---

## 8. 渲染层（Typst）

### 8.1 目录

```
typst/
  main.typ                 # 按 slide.layout 分发；editorial 页码仍在这里
  lib/base.typ             # 单位、字号、fit、rich、icon（不变）
  lib/components.typ       # 页头/页脚/胶囊/卡片/note-bar/结论带（统一度量）
  lib/chart.typ            # 图表（不变）
  lib/elements.typ         # 元素注册表 + 通用元素外壳（占位、最小尺寸）
  elements/
    stats.typ  chart.typ  media.typ  cards.typ  list.typ
    timeline.typ  steps.typ  phases.typ  compare.typ  swot.typ
    layers.typ  panels.typ  example.typ
  frames/
    full.typ  split.typ  stack.typ  grid.typ
    cover.typ  overview.typ  section-intro.typ  center.typ  closing.typ
```

### 8.2 元素渲染契约

```typst
// 恰好画进 width × height；内部用 fit-height 自适应并上报溢出；
// 不画页头/页脚/章节号/结论带；不发分页。
#let render(ctx, el, width, height) = { … }
```

- 每个元素内部自上而下：元素标题（可选）→ 主体；
- 主体布局由元素自己决定（列数、轴、网格），骨架不干预；
- 溢出统一走 `fit-height(width, height, …, slide-index: ctx.index)`；
- 手册式 fit（今天 7 处）逐步迁到 `fit-height`/`fit-scale`，保留 `<slide-overflow>` 语义。

### 8.3 骨架渲染契约

```typst
#let render(ctx, slide) = content-page(ctx, slide, (width, height) => {
  let rects = slots(ctx, width, height, slide.elements)  // 槽位矩形
  // 每个槽位内按顺序堆叠元素，每个元素得到自己的 w×h
})
```

- 骨架只做三件事：页头、槽位切分、把元素画进矩形；
- 页头/页脚/结论带/章节号走统一 `content-page`，不再各写一套；
- 结构骨架（cover/closing/overview/section_intro/center）可以自绘页头，但内容区仍交给元素。

### 8.4 公共度量层（顺手统一）

把今天重复的度量收进 `components.typ`，作为元素/骨架的唯一来源：

- `slide-header` / `wide-header`（含徽章、副标题、分隔线）；
- `badge-pill` / `label-pill` / `tag-pill`（9 处合一）；
- `paper-card` / `sheet`（15 处卡片框的默认值与主题分支）；
- `footnote-line`（5 套页脚合一）；
- `point-row`（chart_focus 与 media 的重复实现合一）；
- `media-placeholder` / `contained-image`（3+2 份复制合一）；
- `section-num`、`takeaway-band`。

### 8.5 fit 与溢出

- 页面级：骨架用 `fit-page`（宽屏 max 1.5）；
- 元素级：元素用 `fit-height(width, height, …)`，只在自己的矩形里缩放；
- 一张幻灯片必须恰好一个 PDF 页面：溢出时 `clip` + marker，绝不进入文档流多占高度；
- 组合越多，溢出组合越多；用「元素 × 骨架 × 三档比例」矩阵测试（§12）。

### 8.6 字号体系（必须同步）

`base.typ:36` 的 `content-load` 会把整页 JSON 的数组长度计入内容量，决定 `slide-type-scale`（150/260 两档）。
把平铺字段收进 `elements[]` 会改变计数：

- `load-skip-keys` 增加 `type` / `slot` / `variant` / `id` / `layout`；
- 元素内部的数据按原字段名计数，保证同一页迁移前后 `content-load` 不变；
- 加一条测试：20 个旧版式 fixture 迁移前后的 `slide-type-scale` 相等。

### 8.7 主题分支

- 元素内部保留今天的 `is-terminal` / `is-glass` / `is-editorial` / `deco.*` 分支；
- 骨架只处理页头与背景；
- 新增主题时，元素外观只改元素文件，不再改 20 个布局。

### 8.8 图片解析

`slide-typst/src/assets.rs` 的 `IMAGE_KINDS` 改成按**元素类型**判断：
只有 `media`（以及 `panels`/`cards` 若未来带图）需要解析图片；不再按 kind 白名单。

### 8.9 注册表与 Rust 接口

- `slide-typst/src/lib.rs`：`TEMPLATES` 增加 `elements/*.typ` 与 `frames/*.typ`；
  `SUPPORTED_KINDS` 改为 `SUPPORTED_LAYOUTS`（9 个骨架）；
- `typst/main.typ`：`layouts` 表换成 `frames` 表，按 `slide.layout` 分发；未知骨架落到 `full` + 占位；
- 元素注册表 `lib/elements.typ`：`type → render`，未知类型返回占位；
- Rust 侧的 `ElementType` / `SlideLayout` 枚举与 Typst 注册表由测试保证一一对应（类似今天 `SUPPORTED_KINDS` 的单测）。

---

## 9. 生成链路

### 9.1 页面规划（不变）

`derive_page_plans` / `enrich` / `infer_signals` 保持现状：产出 `PagePlan`（要点、信号、chart、images、章节号）。

### 9.2 元素计划 + 骨架选择

新增一层确定性推导：

```
PagePlan → 元素计划（必须元素 + 候选组合）→ 骨架（按元素集合与比例）
```

- **必须元素**：`page.chart` → `chart`；`page.images` 非空 → `media`；`section_summary` → `section_intro` 骨架 + `cards(agenda)`；
- **信号推导**（沿用 `layout_scoring` 的 `SCORE_RULES` 思路）：
  数字 → `stats`；并列项 → `cards`；有先后 → `steps`/`timeline`/`phases`；对照 → `compare`；矩阵 → `swot`；长文要点 → `list`；
- **骨架选择**（确定性）：1 个元素 → `full`；`chart`+`list` → `split`；`stats`+`chart` → `stack`；两个小元素 → `split`/`grid`；
  结构页 → 对应结构骨架。

### 9.3 提示词与 schema 同源

今天的等式「表单 == JSON Schema == 提示词」保留，只是从「per-kind」变成「per-element + 骨架」：

- 根 schema：页面字段 + `layout` 枚举 + `elements` 数组（`oneOf` 元素类型）；
- 每个元素类型给一份严格 JSON 示例与字段要求（数量、必填、枚举）；
- 不再在提示词里写「本 kind 专属字段要求」的长字符串（`slides.rs:89-90` 那段 20 个分支）。

### 9.4 强制元素（替代强制 kind）

| 今天 | v2 |
|---|---|
| 带 chart 的页强制 `chart_focus` | 必须包含 `chart` 元素；骨架按是否有点选择 `split`/`full` |
| 带图的页强制 `media` | 必须包含 `media` 元素；骨架按 `media_layout` 选择 |
| section_summary 强制 `section_intro` | 骨架固定 `section_intro`，元素固定 `cards(agenda)` |
| `chart` 数据不让 LLM 写 | 不变：`normalize::ensure_chart_from_page_plan` 覆盖 |
| `media_items` 不让 LLM 写 | 不变：`ensure_media_from_page_plan` 覆盖 |

### 9.5 normalize / validate / repair 按元素

- `apply_component_defaults` 的 16 个 kind 分支 → 每个元素类型的默认值修复；
- `validate` 的 20 组 kind 规则 → 元素自身约束（数量、必填、枚举、图标）+ 骨架槽位约束（类型、容量）；
- `repair` 最后一轮不再整页换版式，而是**换元素类型**（`cards` → `list`），保留页面其余部分；
  `chart` / `media` 元素永远不换；
- 兜底页：先按 page plan 造必需元素，再选一个能放下的骨架；放不下就降级元素数量，而不是换掉整页内容。

### 9.6 多样性分配

`assign_layouts` 的目标函数保留，但单位从 kind 变成**组合**（骨架 + 元素类型序列，如 `split(chart+list)`）。
相邻同类惩罚、30% 上限、Viterbi + 局部搜索都不变；`02-layout-assignment.json` 的记录字段同步改名。

### 9.7 单页重试

- 候选列表 = 能承载本页必需元素（chart/media）的预设置；
- `retry` 后校验从 `slide.kind == layout.kind` 改为「骨架与元素集合符合所选预设」；
- 带 `media_items` 的页仍拒绝重试（会丢图）。

---

## 10. 编辑器（第三步）

### 10.1 信息架构

右栏从「一个版式的表单」变成四段：

1. **页头与页脚**：title / subtitle / section / badge / label / note / footer / takeaway / badges（所有骨架通用）；
2. **骨架**：当前骨架图标 + 名称 + 槽位示意图，「更换骨架」；
3. **元素**：元素卡片列表（类型图标、槽位、上移/下移/删除、展开表单），末尾「添加元素」；
4. **高级 JSON**：v2 契约校验，错误带路径。

### 10.2 换骨架不丢内容

- 换骨架时元素全部保留；
- 新骨架没有旧槽位 → 元素落到 `main`（或最接近的槽位），并提示；
- 新骨架容量不足 → 提示哪些元素放不下，用户可选择删除或取消；
- 换骨架**不再**套用新预设的 defaults（那是「新建页」的行为）。

### 10.3 元素操作

- **添加**：按当前骨架的槽位过滤可选类型，选类型后插入该槽位末尾；
- **删除**：至少保留一个元素（内容页）；
- **换类型**：同「内容形状」的元素可互相转换（`cards`↔`list`↔`stats` 按 item 映射），不兼容字段进「未使用内容」提示；
- **排序**：同槽位内上移/下移。

### 10.4 图表与图片

- 图表：元素表单里的 JSON 框仍是唯一编辑入口，校验与今天一致（150ms 防抖、失焦立即校验）；
- 图片：插入素材仍走 `media_placement`，但目标从「kind=media」改为「本页的 media 元素」；没有就新建一个并选骨架；
- 图表页/封面/目录/结尾仍不能直接转成图片页（保留今天的保护）。

### 10.5 JSON 视图

- 校验 v2 schema：未知字段报路径、元素类型不合法、槽位放不下；
- 用户输入不被静默删除（沿用今天 `filter_slide_json` 恒等的原则）；
- 保存/应用前仍逐页跑 `semantic_errors`。

### 10.6 第二步与其他页面

- 第二步看板的「版式名」改为「预设名 + 元素摘要」（如「左右分栏 · 图表+要点」）；
- 重试对话框列预设置，并显示它能承载的必需元素；
- 导出报告里的「占位页」按元素类型分组（未知元素单独提示）。

---

## 11. 兼容与迁移

### 11.1 版本

- 每页写 `schema: 2`（牌组是页面数组，没有额外的顶层包装）；
- 读取时：有 `layout` → v2；只有 `kind` → v1，走迁移；
- 项目库、`.keynn`、导出、预览共用同一个反序列化入口，迁移只做一次。

### 11.2 v1 → v2 映射

按 §7.1 的 20 行表逐页转换：

- 页面字段原样保留；
- 旧字段按元素分组：`cards`/`stats`/`points`/`phases`/`timeline_events`/`compare_data`/`swot_data`/`media_items` 等进入对应元素；
- 旧 kind 专属但无处安放的字段（如 `side_width`）进元素参数或忽略，记录一次迁移日志；
- 未知 kind：降级为 `full` + `list`（用 `points` 或 `key_points` 造内容），绝不整页变成封面。

### 11.3 导出 / 导入

- `.keynn` 里仍存 `blueprints.json`；新版本导出 v2，旧版本导出的 v1 由读取端迁移；
- 「导出 Typst 工程」的 `deck.json` 用 v2；
- 不需要双向兼容（旧程序读不了新格式是可接受的，但不会丢文件）。

### 11.4 未知类型

- 未知 `layout` → 用 `full` 渲染，页头保留，正文显示「未知骨架」占位；
- 未知元素 `type` → 渲染占位块（显示类型名与摘要），**原始 JSON 保留**，保存时原样写回；
- 与今天 `unsupported-page` 的思路一致：宁可显示占位，不可丢页/丢数据。

### 11.5 序列化

删掉 `SlideBlueprint::Serialize` 里的版式投影。改为：

- 只序列化元素容器 + 页面字段；
- 元素按自身类型投影（`contract_value` 只保留该元素字段）；
- 手工 JSON 的未知字段仍由校验报错，不静默删除。

这一步是整个改造里最关键的「接缝」：投影不删，换骨架保留内容的努力会在写库时前功尽弃。

---

## 12. 实施阶段与验收

| 阶段 | 内容 | 产出 | 验收 | 估算 |
|---|---|---|---|---|
| **P0 设计定稿** | 本文档确认；元素/骨架/预设表冻结 | 文档 + 表 | 你确认 | 0.5 天 |
| **P1 渲染层元素化** | 拆 `elements/`；20 布局改为调用（元素函数先由布局直接传字段）；统一 point-row 与图片占位；不改 JSON | 新 Typst 目录 | 20 个 fixture × 6 主题渲染页数与溢出页集合不变（允许 ≤1px 度量差）；逐页目检 | 4–6 天 |
| **P2 数据模型 v2** | `layout+elements`、v1 迁移、契约、序列化去投影、编辑器读写适配 | core + native | 20 个旧版式迁移后页数/文本/溢出不变；旧项目可打开、可保存；JSON 往返 | 4–6 天 |
| **P3 多元素组合** | `frames/`（含页头/胶囊/卡片框/页脚的公共度量）、骨架槽位、编辑器增删换序、换骨架保留内容、槽位校验 | 编辑器 + Typst | 组合用例（§5.3）全部可编辑、可预览；非法组合被拦截 | 4–6 天 |
| **P4 生成链路元素化** | 元素计划、骨架确定性选择、提示词、normalize/validate/repair、分配、重试 | 生成 | 真机 probe：布局分布、强制元素不丢、repair 不整页换、生成质量不降 | 4–6 天 |
| **P5 清理与回归** | 删旧字段/旧分支；种子数据；文档；CHANGELOG | — | 全量测试；`grep kind` 只剩兼容层；旧牌组回归 | 2–3 天 |

总计约 **18–27 人日**（不含真机生成质量调优的等待时间）。

### 测试矩阵

1. **迁移等价**：`fixtures/all-layout-blueprints.json` 20 页 → 迁移 → 渲染，页数、文本、溢出报告逐项相等；
2. **元素矩阵**：13 元素 × 接受它的骨架 × 3 比例 × 有/无标题 × 最小/最大条目数 → 无编译失败、无静默裁切；
3. **组合矩阵**：`split(chart+list)`、`stack(stats+chart)`、`grid(chart×4)` 等 8 个典型组合 × 3 比例 × 6 主题；
4. **契约**：每个元素类型有 schema、默认值、表单、渲染器、fixture；未知元素保留；
5. **编辑器**：换骨架保留元素、越界放置被拦、JSON 错误路径；
6. **生成**：probe 文档 + 事件快照；chart/media 永不丢失；repair 只换元素。

---

## 13. 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| **投影陷阱**：v2 仍按版式删字段 | 换骨架仍丢内容，改造白做 | P2 第一件事就是删投影 + 回归测试 |
| **字号体系漂移**：`content-load` 因嵌套变化 | 全牌组字号跳档 | `load-skip-keys` + 迁移前后 `slide-type-scale` 相等测试 |
| **溢出组合爆炸** | 某些组合被裁切 | 元素矩阵测试；骨架限制容量；编辑器提示最小尺寸 |
| **LLM 自由组合质量下降** | 版面空洞/重复 | P4 先用预设候选，元素组合作为受约束的实验；probe 对比 |
| **编辑器复杂度** | 用户找不到功能 | 页头/骨架/元素四段式；元素卡片可折叠；预设仍是新建入口 |
| **快照测试大面积重写** | 返工 | P2 集中更新 `editor-schema.json` / `slide-edit.json` / 事件固件，新增迁移固件 |
| **旧 `.keynn` / 旧库** | 项目打不开 | 读取端迁移 + 未知类型占位；不整页降级 |
| **图片/图表强制规则被绕开** | 用户数据静默丢失 | 强制元素在 planning + normalize + validate 三处保留；repair 不换 chart/media |

---

## 14. 备选方案

| 方案 | 做法 | 优点 | 缺点 | 结论 |
|---|---|---|---|---|
| **A. 元素 + 骨架 + 预设（本设计）** | 三层解耦，分五期落地 | 真正解耦；旧观感保留；扩展只需加元素/骨架 | 工作量大；编辑器要重做 | **推荐** |
| B. 只拆渲染层 | Typst 拆公共元素，数据模型不动 | 风险最低，代码复用 | 用户级灵活性为零；换版式仍丢内容 | 可作为 P1 单独先上 |
| C. 每页加「附加带」 | 保留 kind，给部分版式加可选数字条/图表带 | 改动小，解决 20% 场景 | 组合仍是白名单；字段继续膨胀 | 不推荐 |
| D. 自由画布 | 元素绝对坐标 + 拖拽 | 完全自由 | LLM 不可控；宽屏/主题/响应式全失效 | 不推荐 |

---

## 15. 待确认决策

1. **生成端自由度**：先保持「模型选预设、编辑器可自由组合」（稳妥），还是这一期就让模型直接输出元素组合？
2. **预设去留**：20 个旧版式保留为「版式预设」（推荐，用户心智与生成质量都稳），还是收敛成 8 个骨架 + 元素库？
3. **迁移策略**：旧牌组自动无损迁移、保存时升级（推荐），还是保留 v1 只读、只有新页用 v2？
4. **首版范围**：13 个元素一次做全（推荐，避免新旧两套并存），还是先做 8 个高频元素、其余版式暂留整页渲染？

---

## 16. 实施进展

### P1 渲染层元素化（完成）

已抽出并接入（每个元素都先与改造前的基准逐像素对比）：

| 元素 | 来源布局 | 状态 |
|---|---|---|
| `swot` | swot | ✅ 16:9 / 32:9 / 48:9 逐像素一致 |
| `compare` | compare | ✅ |
| `timeline` | timeline | ✅ |
| `steps` | step_flow | ✅ |
| `example` | focus_example 右侧 | ✅ |
| `chart` | chart_focus 右侧 | ✅ |
| `stats` | stat_board | ✅ |
| `layers` | split_layers 右侧 | ✅ |
| `panels` | spotlight 侧栏 | ✅ |
| `media` | media 正文 | ✅ |
| `list` | section_list（`numbered`）+ chart_focus/media（`bullets`） | ✅ |
| `cards` | feature / outcome / issue / agenda / icon | ✅ 五种 variant 全部抽出 |
| `phases` | process 阶段列 | ✅ |

基础设施：`typst/elements/`、`typst/lib/elements.typ`（类型 id → render 注册表）、
`typst/lib/media.typ`（图片占位 / contain / 宫格，合并 3 份占位与 2 份 contain 复制）。

验收证据：`target/p1-baseline/` 与 `target/p1-work/` 三档比例的 20 页 PNG 对比，
`max mean 0.000`、`pages that moved: 0`；六个主题 16:9 渲染均无溢出；`cargo test -p slide-typst` 全过。

**调整**：`typst/frames/` 与剩余的页头 / 胶囊 / 卡片框 / 页脚度量统一移到 P3——
骨架只有在牌组真正携带 `elements[]` 之后才有意义，先建会得到无法测试的死代码；
这些公共度量也会在骨架落地时一次性收口。

下一步：P2 数据模型 v2（`layout + elements[]`）、v1 迁移、契约去投影、core / native 适配。

### P2 数据模型 v2（进行中）

已完成第一步：**可证明无损的 v1 ↔ v2 映射**。

- 新模块 `crates/huanshu-core/src/slide_v2.rs`：
  - `migrate` / `to_legacy`：单页 v1 ↔ v2；
  - `migrate_deck` / `deck_to_legacy` / `migrate_deck_json` / `parse_deck`：整副牌组与字符串入口；
  - 20 个旧 kind 全部映射到 `layout + elements[]`，未知 kind 降级为 `full + list`，保留正文。
- 测试锁定：`fixtures/all-layout-blueprints.json` 的 20 页逐页 `to_legacy(migrate(x)) == x`（忽略 null / 空数组），
  迁移幂等、frame / element id 合法、未知 kind 不丢正文。
- **存储已切到 v2**：`db::update_project_blueprints` 统一 `migrate_deck_json` 后落库（编辑器保存、生成组装、seed、
  `.keynn` 导入都经过它）；读侧 `parse_deck` / `deck_to_legacy` 投回 v1。
- 过渡期 API 仍是 v1：`SlideBlueprint::Serialize`（编辑器、Typst、事件）保持扁平字段，P3 再切到 `elements[]`。
- native 适配：`GenerationStore::load_from_deck` 与 `WorkflowPage` 读项目牌组时先 `deck_to_legacy`。

证据：`cargo test -p huanshu-core` 全过（v2 落库后 seed / 生成 / 存储 / 契约测试均通过）；`cargo check -p huanshu-native` 通过。

**v2 契约**（`slide_v2::problems`）：layout / slot / 槽位容量 / 每个元素的必填 payload（stats、cards、swot 四象限、
compare 左右、chart 非空…）都有检查；迁移后的 20 页全部通过，坏页有具体路径。测试 7 项。

剩余 P2：
1. `SlideBlueprint` 的字段与元素枚举收敛（去掉 41 个字段的扁平联合体）；
2. 编辑器改为读写 v2（元素表单、槽位校验）；
3. 快照与固件更新。

### P3 多元素组合（完成）

已落地：

- **预设即命名骨架**：`migrate` 直接写 `layout: <kind>`（20 个预设 id）；`frames/preset.typ` 把
  `elements[]` 还原成该版式的扁平字段，再调用现有 `layouts/registry.typ`——20 个旧版式的几何、主题分支原样复用。
- **内容骨架**：`typst/frames/` 的 `full` / `split` / `stack` / `grid`，供新组合使用；
  `frames/registry.typ` 同时登记 20 个预设与 4 个通用骨架，`main.typ` 先看 `slide.layout`，没有才回落到旧 `kind`。
- **导出/预览已切到 v2**：`prepare_export_values` 最后统一 `migrate_deck`，Typst 收到 `layout + elements[]`。
- **像素级回归**：`crates/huanshu-core/tests/slide_v2_render.rs` 把 20 页 fixture 迁移后渲染，与 v1 逐页 PNG 字节相等。
- **字号**：`content-load` 跳过 `schema` / `layout` / `type` / `slot` / `variant`，`elements` 数组只按子项计数。
- **编辑器（最小可用版）**：`editor_deck` 让预设页仍走旧表单，通用 `layout + elements[]` 页显示元素面板：
  骨架 chips（full/split/stack/grid）、页面字段、元素卡片（slot 选择、上移/下移/删除）、13 种元素的「+ 添加」
  （带合法的最小 payload），元素内容在「高级 JSON」里编辑；侧栏新增「新建组合页」。
  切换骨架按 `layout_slots` 重新分配 slot（左右 = 主区/侧栏交替），新增元素走 `slot_for_new_element`；
  `grid` 每个元素各占一格，预设页每种元素只允许一个（`problems` 拒绝重复）。
  保存/应用走 `slide_v2::problems`，服务端 `update_project_blueprints` 也接受 v2。
- **v2 页面可保存、可导出**：新增 `v2_combination_pages_save_and_prepare_for_export` 覆盖保存、读取、导出准备。

剩余（不计入 P3）：
1. `chart` 的 `chart.data` 仍走高级 JSON（标题、来源有表单）；其余元素已有列表 / 对象表单；
2. 生成端把预设之外的组合也写成 v2（当前生成仍产出预设，经迁移落库）。


### P4 生成链路（按确认延后）

确认的决策是「先预设、编辑器自由组合」：生成仍产出 20 个预设（落库前迁成 v2），元素计划、
骨架确定性选择、按元素 repair 留到下一阶段评估。编辑器已能自由组合，不受此限制。






