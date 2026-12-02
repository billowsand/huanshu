# 幻述 - AI 演示文稿生成工作室

[![CI](https://img.shields.io/github/actions/workflow/status/billowsand/huanshu/ci.yml?style=flat-square&logo=github)](https://github.com/billowsand/huanshu/actions)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.85+-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![Typst](https://img.shields.io/badge/render-Typst-in--process-239dad?style=flat-square&logo=typst)](https://typst.app)
[![GPUI](https://img.shields.io/badge/native-GPUI-455a64?style=flat-square)](https://github.com/zed-industries/zed)

> 把一份 Markdown 材料变成一套可以直接讲的演示文稿 —— AI 选版式，Typst 负责排版，完全本地运行

![幻述：生成看板](docs/screenshots/step2-generate.jpg)

<sub>第二步「AI 生成」：每页独立状态与进度，右侧是这一页的蓝图、校验与重试</sub>

## 30 秒上手

纯 Rust 项目：不需要 Node.js / bun，也不需要 WebView2，只要有 Rust 工具链。

```bash
git clone https://github.com/billowsand/huanshu.git
cd huanshu
cargo run -p huanshu-native --release
```

打开应用后，先在「设置」里填写 LM Studio 的模型名称
（LM Studio 需要在 Local Server 界面启动，加载聊天模型 + Embedding 模型）。

> 首次运行不想接模型，可以在沙箱目录里灌一批演示项目：
> `$env:HUANSHU_HOME = 'E:\huanshu\target\sandbox-home'` 后执行
> `cargo run -p huanshu-core --example seed_demo -- $env:HUANSHU_HOME`。

## 功能特点

- **三步生成**：素材准备 → AI 生成 → 编辑完善
- **智能布局**：AI 为每页给出 2–3 个版式候选，再由全局分配器均衡整副牌组（19 种版式）
- **多比例支持**：16:9 标准、32:9 超宽、48:9 全景；宽屏页会要求更多内容，标题带铺满整行、正文按 4 列铺开，稀疏页自动放大到填满画布
- **并发生成**：多页并行处理，实时跟踪每页状态；单页可单独重试
- **本地运行**：基于 LM Studio 或任意 OpenAI 兼容服务（可走 SOCKS5 代理），完全离线可用
- **实时预览**：生成过程实时展示，进度一目了然
- **一个渲染器**：屏幕上的幻灯片、编辑器预览和 PDF 都是同一份 Typst 排版结果，屏幕上看到的就是导出的
- **原生 PDF 导出**：内嵌 Typst 直接把蓝图排版成矢量 PDF（19 种模板 × 6 套主题），不需要浏览器或外部 CLI；导出结果会列出占位页、被裁切的页与缺失的图片
- **原生界面**：整个应用就是这一个 Rust 程序（`apps/huanshu-native`，GPUI 绘制），无需浏览器与 WebView2
- **主题与图表**：6 套主题（便签·稿纸、终端·纸、终端·墨、报刊·钴蓝、暗·琥珀、暗·星图）；`chart` 围栏块生成数据图表页（折线 / 柱状 / 环形 / 分组柱状 / 堆叠面积），`$...$` / `$$...$$` 数学公式同样由 Typst 排版
- **按页插图**：生成后在第三步把素材库图片插入指定页；图文版式支持文左图右 / 图左文右 / 文上图下 / 图上文下 / 纯图 / 主图+缩略，图片区按 1 / 2 / 3 / 4 张分别构图，也可拆成「一张一页」
- **加密导出**：AES-256-GCM 加密的项目文件导出与导入

## 界面截图

三步工作流（原生 GPUI 版）：

<table>
<tr>
<td align="center" width="33%"><img src="docs/screenshots/step1-prepare.jpg" alt="第一步 准备素材"><br><sub>第一步 · 准备素材：Markdown、生成粒度、比例、素材库</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/step2-generate.jpg" alt="第二步 AI 生成"><br><sub>第二步 · AI 生成：逐页进度、蓝图校验、单页重试</sub></td>
<td align="center" width="33%"><img src="docs/screenshots/step3-edit.jpg" alt="第三步 编辑完善"><br><sub>第三步 · 编辑完善：版式表单 + Typst 实时预览 + 导出 PDF</sub></td>
</tr>
</table>

演示模式：同一副牌组，左列是「便签·稿纸」，右列是「暗·琥珀」（截图取自同一份 26 页的演示文稿）：

<table>
<tr>
<td align="center" width="50%"><img src="docs/screenshots/presentation-notes-cover.jpg" alt="便签·稿纸 封面"><br><sub>便签·稿纸 · 封面</sub></td>
<td align="center" width="50%"><img src="docs/screenshots/presentation-dark-cover.jpg" alt="暗·琥珀 封面"><br><sub>暗·琥珀 · 封面</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/presentation-notes-chart.jpg" alt="便签·稿纸 图表页"><br><sub>便签·稿纸 · 数据图表页（右侧柱状图，左侧解读）</sub></td>
<td align="center"><img src="docs/screenshots/presentation-dark-donut.jpg" alt="暗·琥珀 图表页"><br><sub>暗·琥珀 · 数据图表页（环形图）</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/presentation-notes-compare.jpg" alt="便签·稿纸 对比页"><br><sub>便签·稿纸 · 双栏对比</sub></td>
<td align="center"><img src="docs/screenshots/presentation-dark-grid.jpg" alt="暗·琥珀 特性网格"><br><sub>暗·琥珀 · 特性网格</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/presentation-notes-spotlight.jpg" alt="便签·稿纸 焦点页"><br><sub>便签·稿纸 · 焦点页（图片铺排）</sub></td>
<td align="center"><img src="docs/screenshots/presentation-dark-quadrants.jpg" alt="暗·琥珀 四象限要点页"><br><sub>暗·琥珀 · 四象限要点页</sub></td>
</tr>
</table>

> 截图里的演示文稿由幻述自己生成（《把好想法，讲清楚》，26 页），用的就是本仓库的版本。

## 环境要求

| 工具 | 版本 | 说明 |
|------|------|------|
| [LM Studio](https://lmstudio.ai/) | 任意 | 需加载聊天模型和 Embedding 模型 |
| Rust | 1.85+ | 编译整个应用（纯 Rust，不需要 Node.js / bun） |

## 安装运行

想直接用：到 [Releases](https://github.com/billowsand/huanshu/releases) 下载——Windows 与 macOS 都有：

| 产物 | 说明 |
|---|---|
| `HuanshuNative_*_x64-setup.exe` | Windows 安装包（currentUser 静默 `/S`，卸载 `uninstall.exe /S`） |
| `huanshu-native_windows_x64.exe` | Windows 免安装单文件，不需要 WebView2 与 VC++ 运行库 |
| `HuanshuNative_*_macos_*.dmg` / `huanshu-native_macos_*.zip` | macOS 版（`.app`，Apple 芯片与 Intel 通用） |

本机出包：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-native.ps1   # Windows
scripts/package-native-macos.sh --universal                                    # macOS
```

从源码运行：

```bash
cargo run -p huanshu-native --release
```

## 使用步骤

### 第一步：准备素材

1. 输入项目名称
2. 粘贴或上传 Markdown 内容
3. 选择生成粒度：**H2**（每个 `##` 一页）或 **H3**（每个 `###` 一页）
4. 选择幻灯片比例：16:9 / 32:9 / 48:9
5. 可选上传配图
6. 点击 **开始生成**

### 第二步：AI 生成

等待生成完成，实时查看：
- 当前阶段（初始化、页面规划、布局规划、内容生成、修复验证）
- 每页的独立生成状态与进度
- 每个阶段的具体日志
- 点击日志可查看详细 Prompt 和输出

### 第三步：编辑完善

1. 左侧是全部幻灯片，右侧是当前页的实时预览（Typst 排版，改字即刻更新）
2. 中间的表单按版式给出字段：标题、副标题、要点、图表 JSON、素材引用……
3. 版式不合适就换版式，改动当场重排
4. 单页没生成好，可以回到第二步单独重试
5. 满意后进入演示模式，或导出 PDF / `.keynn`

## 幻灯片生成机理

### 整体流程

```
Markdown 文档
     │
     ▼
┌─────────────────┐
│  解析文档        │  input.rs
│  parse_markdown │  title / intro / sections / subsections / chart 围栏块
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  分页            │  planning::derive_page_plans   按标题层级分页（不调 LLM）
│  page plans     │  图片不参与生成；生成后在第三步按页插入
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  2a 并发规划     │  slides::plan_single_page
│  候选版式        │  每页按 content_shape / argument_mode /
│                 │  density / visual_need 打分，给 2–3 个候选
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  2b 全局分配     │  planning::assign_layouts（纯 CPU、确定性）
│  版式分配        │  最大化 Σscore − 3·相邻同款 − 1·隔页同款
│                 │  − 2·单一版式超出 30% 上限
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  2c 并发生成     │  generate_single_page_pipeline
│  内容生成        │  content → normalize → validate
│                 │  失败带反馈重写，最多 3 轮 + 兜底版式
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  装配输出        │  assemble_slides：追加封面 / 目录 / 结尾
└────────┬────────┘
         │
         ▼
   Typst 渲染：缩略图 / 编辑器预览 / 演示 / PDF 导出
```

### 图表数据（```chart 围栏块）

Markdown 正文中可以用 ` ```chart ` 围栏块直接携带图表数据，归属其所在的 H2/H3 小节。
正文较短时，小节的第一张图与文字同页，生成 `chart_focus` 版式（左侧要点解读 + 右侧图表）；正文较长（约 300 字以上）时拆成两页，
文字页照常选版式，图表紧跟着单独成页。多出的图各追加一页。

````markdown
## 经营回顾

### 交付情况

业务逐季提速，Q3 起增速明显加快。

```chart
{
  "type": "bar",                        // line | bar | donut | grouped_bar | stacked_area
  "title": "季度交付量",
  "data": [
    { "quarter": "Q1", "count": 12 },
    { "quarter": "Q2", "count": 19 },
    { "quarter": "Q3", "count": 27 }
  ],
  "encoding": { "x": "quarter", "y": "count" },
  "source": "user_input"                // 决定来源角标：llm_generated 显示「⚠ 示例数据」
}
```
````

多系列图（`grouped_bar` / `stacked_area`）额外需要 `series: [{ "key": "列名", "name": "图例名" }]`，
`donut` 用 `encoding.label` / `encoding.value` 指认分类与数值列。

图表渲染只有一份实现：`crates/slide-typst/typst/lib/chart.typ` 用 Typst 原生绘制，
缩略图、演示、编辑器预览和 PDF 导出走的是同一段代码，不再经过浏览器图表库。
配色来自每套主题的 `chart` 字典（`palette` 六色、网格线、坐标轴），换主题自动跟随；
画不出来的数据（类型未知、缺列、非数字）显示占位和原因，不会让整份导出失败。

图表数据由代码从 Markdown 原样挂到页面上，模型只负责写解读文字——数据错了用户一眼能看出来，
也不会在反复重写的过程中被模型改掉。

### 数学公式

正文里的 `$...$`（行内）与 `$$...$$`（块级）会被识别：幻灯片与 PDF 里由 Typst 排版
（PDF 侧经 mitex 转换后在同一次排版中求值），原生界面第一步的预览也是 Typst 出图；
写不出正确公式时回退成原文，不会让整份导出失败。

### 核心数据结构

**PagePlan** - 页面规划单元
```json
{
  "page_id": "p1",
  "section_title": "背景介绍",
  "subsection_title": "市场现状",
  "page_title": "市场规模",
  "objective": "让观众了解市场规模",
  "key_points": ["全球市场 5000 亿", "年增长率 15%"],
  "content_shape": "overview|summary|comparison|architecture|timeline|workflow|matrix",
  "layout_intent": "左图右文",
  "visual_need": "text_only|image_optional|image_required",
  "object_count": "single|pair|multi",
  "argument_mode": "parallel|sequential|layered|summary|evidence|causal|warning",
  "density": "low|medium|high",
  "preferred_assets": ["图表", "数据"],
  "page_role": "content|section_summary"
}
```

**SlideBlueprint** - 幻灯片蓝图
```json
{
  "id": "uuid",
  "kind": "FeatureGrid",
  "aspect_ratio": "ratio_16x9",
  "cards": [...],
  "panels": [...],
  "layers": [...],
  "timeline_events": [...],
  "steps": [...],
  "compare_data": {...},
  "swot_data": {...},
}
```

### 19 种幻灯片模板

| 模板 | 用途 | 关键字段 |
|------|------|---------|
| `Cover` | 封面 | badges, title, subtitle |
| `Closing` | 结尾 | badges, title, subtitle, note |
| `Overview` | 目录 | items |
| `SectionIntro` | 章节预览 | cards |
| `FeatureGrid` | 特性网格 | cards (3+ 项) |
| `Spotlight` | 焦点展示 | image, panels, label |
| `Media` | 图文（手动插图） | points, media_items, media_layout |
| `SplitLayers` | 分层架构 | left_items, layers |
| `SectionList` | 有序列表 | list_items |
| `FocusExample` | 论点+案例 | points, example_title, example_body |
| `OutcomeGrid` | 成果展示 | cards |
| `CenterGrid` | 中心网格 | center_items, badge |
| `Timeline` | 时间线 | timeline_events |
| `StepFlow` | 步骤流 | steps |
| `Process` | 多阶段流程 | phases |
| `Compare` | 双栏对比 | compare_data |
| `IssueStack` | 问题堆叠 | cards, panels |
| `Swot` | SWOT 分析 | swot_data |
| `ChartFocus` | 数据图表解读 | points, chart |

（表里是 Rust 的枚举名；落到 JSON 与数据库里是 snake_case：`cover`、`chart_focus`……
旧数据里出现的未知版式会降级为封面而不是整副牌组反序列化失败。）

### 布局选择策略

分两步，先每页独立判断，再整副牌组一起权衡：

**第一步，逐页打候选。** 模型根据 PagePlan 的这些信号给本页排版式候选（2–3 个，带分数）：

1. **content_shape**：内容形态（概览/总结/对比/架构/时间线/流程/矩阵）
2. **object_count**：对象数量（单/双/多）
3. **argument_mode**：论证模式（并行/顺序/分层/总结/证据/因果/警示）
4. **density**：信息密度（低/中/高）
5. **visual_need**：视觉需求（纯文本/可选图/需配图）

候选随后过一遍适用条件表：内容放不下的版式（例如超宽比例下的双栏、单图版式）会被剔除；
带图表的页固定用 `chart_focus`，章节小结页固定用 `section_intro`——这两种情况不交给模型决定。

**第二步，整副牌组一起分配。** `planning::assign_layouts` 在候选集合上求最优组合，
目标函数是「总分 − 相邻同款惩罚 − 隔页同款惩罚 − 单一版式超出 30% 上限的惩罚」。
这一步不调模型，纯 CPU、确定性：同样的候选集合必然得到同样的牌组，也就不会出现「翻两页回到同一个版式」。

模型没给出可用候选时（或者修复到最后一轮仍然失败），走的是同一张版式打分表兜底，
按页面信号给所有内容版式排名，再过滤掉不适用的那些。

## 多比例幻灯片

支持三种幻灯片比例，适应不同展示场景：

| 比例 | 分辨率 | 适用场景 |
|------|--------|---------|
| 16:9 | 1280×720 | 标准屏幕、投影仪 |
| 32:9 | 2560×720 | 超宽显示器、双屏拼接 |
| 48:9 | 3840×720 | 全景展示、LED 长屏 |

- 生成时 LLM 会根据比例自动调整布局（如 FeatureGrid 使用更多列）
- 播放时幻灯片拉伸至全屏，确保在对应屏幕上完美呈现

## 独立播放器（`huanshu-player`）

演示功能也能单独跑：一个只读的播放器，只做一件事——把 PDF 或 `.keynn` 放好。

- **输入**：任意 PDF（幻术导出的、PowerPoint / Keynote / WPS 导出的都行）与幻术工程包 `.keynn`（含加密包）。
- **三种铺法**：等比（黑边）/ 拉伸铺满 / 补边（用主题底纹）。
  PDF 的拉伸直接在光栅化里做（x/y 各自缩放），不是把位图拉大，字仍然清晰；
  `.keynn` 由 Typst 现渲染，与编辑器里的演示一致。
- **主题只换播放器外壳**（舞台底纹、控制条、胶片条）：PDF 是成品画面，内容不跟着变；
  `.keynn` 是源数据，换主题会重新渲染幻灯片。
- **字体设置**：播放器有自己的字体设置（首页或播放控制条打开，`--fonts` 可直达），
  改完立即保存到 `player.json` 并重渲 `.keynn`；PDF 已是成品画面，不受影响。
- 打开即全屏，`←` `→` / 空格 / PageUp/PageDown / Home/End 翻页，`S` 切铺法，`F` 全屏，
  `Esc` 先退全屏再回首页；翻页箭头只在鼠标贴到屏幕左/右边缘时出现，平时不压在幻灯片上；
  首页有最近打开，也可以把文件拖进窗口。
- 不读数据库、不生成、不改用户数据：设置存在 `<数据目录>/player.json`。

```powershell
# 开发
cargo run -p huanshu-native --bin huanshu-player -- 讲稿.pdf
cargo run -p huanshu-native --bin huanshu-player -- 讲稿.keynn --theme light-notes --stretch pad

# 便携版 exe -> dist-package/huanshu-player_windows_x64.exe
# 安装包   -> dist-package/HuanshuPlayer_<版本>_x64-setup.exe（独立产品身份，可与编辑器并存）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-native.ps1 -Player

# Linux / Arch：独立 pacman 包 -> dist-package/huanshu-player-<版本>-1-x86_64.pkg.tar.zst
scripts/package-native-linux.sh --player
sudo pacman -U dist-package/huanshu-player-<版本>-1-x86_64.pkg.tar.zst
```

## 加密导出 / 导入

支持将项目导出为加密的 `.keynn` 文件：

- **加密算法**：AES-256-GCM
- **密钥派生**：Argon2id
- **密码要求**：至少 8 字符，包含大小写字母和数字
- 导入时自动检测文件是否加密，加密文件需输入密码解锁

## 项目结构

纯 Rust workspace：业务逻辑全在 `crates/huanshu-core`（不依赖任何界面框架），
`apps/huanshu-native` 是界面层（lib + 编辑器 `huanshu-native` 与播放器 `huanshu-player` 两个 bin），只做转发：

```
huanshu/
├── crates/
│   ├── huanshu-core/             # 业务内核：生成、存储、导出、设置（无界面依赖）
│   │   └── src/
│   │       ├── generator/        # 生成器
│   │       │   ├── planning.rs     #   分页、版式候选、全局分配
│   │       │   ├── slides.rs       #   逐页候选与内容生成流水线
│   │       │   ├── layout_rules.rs #   版式适用条件表（唯一的模板白名单来源）
│   │       │   ├── layout_scoring.rs #  LLM 失败时的确定性兜底打分
│   │       │   └── normalize.rs    #   规范化、默认值修复
│   │       ├── services/         # services::generation / projects / storage / export …
│   │       ├── editor_schema.rs  # 编辑器版式表与表单定义（前端读它）
│   │       ├── chart_check.rs    # 图表数据校验（单一实现）
│   │       ├── preview.rs        # 缩略图调度与像素渲染
│   │       ├── db.rs             # SQLite
│   │       ├── crypto.rs         # AES-256-GCM + Argon2id
│   │       ├── input.rs          # Markdown 解析
│   │       ├── lmstudio.rs       # OpenAI 兼容模型服务
│   │       └── types.rs          # 类型定义与 19 种版式
│   └── slide-typst/              # Typst 渲染器（进程内嵌编译器）
│       ├── src/                  #   lib.rs / assets.rs / icons.rs / math.rs
│       └── typst/                #   main.typ、lib/{base,components,chart}.typ
│           ├── layouts/          #     19 个版式，一个文件一个
│           └── themes/           #     6 套主题 token 与页面背景
├── apps/
│   └── huanshu-native/           # 界面（Rust + GPUI Kit）：lib + 两个 bin
│       └── src/
│           ├── lib.rs / main.rs  #   编辑器（huanshu-native）
│           ├── bin/player.rs     #   播放器（huanshu-player，代码在 src/player/）
│           └── shell / router / theme / pages
├── assets/
│   ├── carbon/                   #   内嵌的 Carbon 图标集（Apache-2.0，构建脚本读它）
│   └── app-icon/                 #   exe / .app 图标（由 scripts/generate_brand_assets.py 生成）
├── fixtures/                     # 牌组 fixture（版式回归用）
├── docs/                         # 设计文档、原生界面对照表、截图
└── scripts/                      # 打包脚本（Windows / macOS）与品牌素材生成
```

## 配置说明

### 生成设置

| 参数 | 说明 | 默认值 |
|------|------|--------|
| `concurrency` | 并行生成数量 | 3 |
| `repair_rounds` | 修复轮次 | 3 |
| `granularity` | H2 或 H3 | H2 |
| `aspect_ratio` | 16:9 / 32:9 / 48:9 | 16:9 |

### LM Studio 设置

| 参数 | 说明 | 默认值 |
|------|------|--------|
| base_url | API 地址 | http://localhost:1234 |
| chat_model | 聊天模型名称 | - |
| embedding_model | Embedding 模型 | - |
| api_key | API 密钥（可选） | - |

### SOCKS5 代理

在「设置 → 模型服务配置」中，每个服务（大语言模型、向量模型、多模态模型）均可独立启用 SOCKS5 代理：

- 代理地址填写 `socks5://127.0.0.1:1080`，也支持 `socks5h://` 和 IPv6 地址；必须填写端口。
- 需要认证时同时填写代理用户名和密码，无需认证则两项留空。
- 点击「获取模型」可测试尚未保存的代理配置；保存后应用于文稿优化、幻灯片生成与修复、向量检索和图片理解。
- 启用后，HTTP/HTTPS 模型请求通过 SOCKS5 隧道传输，模型域名由代理解析，HTTPS 仍验证服务端证书。代理失败时返回错误，不回退直连。
- 默认关闭，关闭时直接连接；本地模型与云端模型可以分别选择连接方式。云端服务需提供应用所使用的 OpenAI 兼容 API。
- 配置随模型设置保存到数据目录的 `settings.json`；代理密码与 API Key 一样保存在此文件中。

## 局限性 / 已知问题

- **模型 API 兼容性**：支持本地或云端 OpenAI 兼容服务，尚未适配其他提供商的原生 API；SOCKS5 代理只负责网络传输。
- **仅支持 Markdown 输入**：暂不支持 Word、PDF 等格式直接导入
- **中英文标题优化**：模板布局对中英文混排的优化有限
- **Embedding 模型必需**：图标语义匹配依赖 Embedding 模型，不加载会导致图标匹配失效

## 项目状态

🚧 **Beta** — 功能已基本完整，但仍在积极开发中，可能存在 breaking change。

界面就是原生 GPUI 版（Tauri + Vue 版已删除）；迁移期的逐页功能对照表见
[`docs/native/parity.md`](docs/native/parity.md)。

路线图：
- [x] 云端 OpenAI 兼容服务（可走 SOCKS5 代理）
- [x] 原生界面完全取代 Tauri 版（纯 Rust 工程，无需 Node.js / WebView2）
- [ ] 支持更多输入格式（Word、PDF）
- [ ] 更多幻灯片模板
- [ ] 插件系统

## License

[MIT](LICENSE)
