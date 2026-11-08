---
name: huanshu-deck
description: 把稿子、聊天内容或 Markdown 直接制作成幻述（Huanshu）最终幻灯片，使用随技能携带的 Windows huanshu-deck.exe 生成可导入的 .keynn、同版 PDF 和逐页预览，并执行严格契约、沙箱导入、溢出与缺图验收。用户要求“直接生成幻述幻灯片”“生成 keynn”“绕过第一步直接出片”“制作最终演示文件”时使用；只需要第一步 Markdown 源稿时改用 huanshu-markdown。
---

# 幻述最终幻灯片制作

直接交付能导入幻述、继续编辑、演示和导出的完整项目，不停留在 Markdown、版式建议或未经验证的 JSON。最终至少交付 `.keynn` 与 PDF，并实际检查逐页预览。

Windows 正常执行只需本 skill 与 `huanshu-deck.exe`，不需要幻述源码、Cargo、Rust、Python 或 LM Studio。exe 已包含打包、真实导入、严格契约、Typst PDF 和 PNG 渲染能力。

## 输入、输出与便携分发

- 完整读取用户材料。没有材料时先索取；不编造事实、数据、引文、来源或图片。
- 用户指定输出位置时遵从。默认使用 `output/<标题>-deck/`，若已存在则使用 `output/<标题>-deck-2/` 等，不覆盖其他作品。修复本轮产物时可以覆盖自己刚生成的文件。
- 在作品目录准备 `source.md`、`blueprints.json`、`media.json`；有图片时准备 `assets/`。
- 默认比例 `ratio_16x9`，默认渲染主题 `light-editorial`。用户另有要求时使用合法值。
- 成功后目录包含 `source.md`、`blueprints.json`、`media.json`、`assets.json`、`<标题>.keynn`、`<标题>.pdf`、`preview/`，以及素材副本。
- 便携分发技能时同时携带 `huanshu-deck.md` 和 `huanshu-deck.exe`。另一台 Windows 机器不需要源码或构建工具；macOS 不能使用此 exe，需另行构建。

## 一、先设计内容，再选择版式

1. 提取主题、受众、核心结论、事实、数字和必要的不确定性，建立清晰叙事；按材料调整，不生搬硬套。
2. 通常制作 8–16 页。第一页 `cover`，第二页 `overview`，最后 `closing`；中间按内容选版式，可用 `section_intro` 分隔较长章节。短材料可减少，长材料可拆分，但不凑页数、不强行用满 18 种版式。
3. 一页一个核心意思。标题尽量表达结论；列表各项平行、长度接近，卡片不能只是重复同一句正文。
4. `section` 使用真实两位章节号，如 `01`、`02`。封面、总览、结尾和不属于章节的页面可省略。
5. 所有文本字段使用纯文本：不要写 Markdown、HTML、链接语法、列表标记或字段内换行。只有源材料中的公式可用 `$...$` / `$$...$$`。
6. 正文页标题建议不超过 26 个汉字，卡片标题不超过 12 个汉字，单条正文通常 20–55 个汉字。封面主标题尽量控制在 6–10 个汉字，章节导览的窄栏标题更要短；逐页检查必须排除孤字、孤词换行。
7. 图标是可选项。只使用确定存在的 Carbon 名称，如 `i-carbon:document`、`i-carbon:chart-bar`、`i-carbon:checkmark`、`i-carbon:warning`、`i-carbon:time`、`i-carbon:idea`；不确定就省略，不要发明。
8. `tone` 只用 `amber`、`blue`、`green`、`red`，保持整副牌组色彩有节制。

## 二、18 种版式契约

只写下表列出的字段和实际需要的可选字段。不要从其他版式复制多余字段：应用导出采用严格契约，多一个字段也会失败。

| kind | 使用场景与内容要求 | 页面字段（均含 `kind`、`title`） |
|---|---|---|
| `cover` | 封面；一句副标题，0–3 个短标签 | `aspect_ratio`、`subtitle`、`badges` |
| `overview` | 全场导航；通常 3–5 项，编号连续 | `section`、`note`、`overview_items` |
| `section_intro` | 章节开场；2–6 张后续主题卡，不写成总结 | `section`、`badge`、`subtitle`、`note`、`cards` |
| `feature_grid` | 并列能力/特征；2–4 张均衡卡片 | `section`、`subtitle`、`note`、`cards` |
| `spotlight` | 一张主图或多图 + 侧栏解读；唯一图片版式 | `label`、`label_tone`、`panels`、`image`、`images`、`placeholder`、`side_width` |
| `split_layers` | 真实架构/层级；左侧解释职责，右侧 2–5 层 | `section`、`layers_title`、`subtitle`、`left_items`、`layers`、`footer` |
| `section_list` | 有顺序的清单；2–4 项 | `section`、`subtitle`、`list_items` |
| `focus_example` | 论点 + 具体例子；2–4 点，可带排序 | `section`、`ranking_title`、`subtitle`、`points`、`example_title`、`example_body`、`ranking` |
| `outcome_grid` | 成果/收益；2–4 张结果卡 | `section`、`subtitle`、`note`、`cards` |
| `center_grid` | 一个中心结论 + 2–4 个支撑点 | `badge`、`accent`、`center_items`、`footer` |
| `timeline` | 真实时间序列；3–5 个事件，不能伪装普通步骤 | `section`、`subtitle`、`timeline_events`、`footer` |
| `step_flow` | 2–5 个线性步骤 | `section`、`subtitle`、`direction`、`steps`、`footer` |
| `process` | 2–4 个阶段，每阶段 2–4 个子步骤和一句结论 | `section`、`summary`、`subtitle`、`phases`、`footer` |
| `compare` | 两侧同维度对比；2–4 个平行比较项 | `section`、`subtitle`、`compare_data`、`footer` |
| `issue_stack` | 2–4 个问题/障碍及具体表现 | `section`、`subtitle`、`cards`、`footer` |
| `swot` | 确有内外部优劣分析时使用；恰好四象限 | `section`、`subtitle`、`swot_data` |
| `chart_focus` | 一张真实图表 + 2–4 条解读 | `section`、`subtitle`、`points`、`chart`、`footer` |
| `closing` | 收尾；总结行动或交流方式，不只写空洞感谢 | `subtitle`、`note`、`badges` |

除 `cover` 的 `aspect_ratio` 外，不要把比例写入其他页面。合法比例为 `ratio_16x9`、`ratio_32x9`、`ratio_48x9`。

### 常用嵌套结构

以下是字段形状，不是要求每页塞满所有可选键。省略没有内容的可选键，不写空字符串凑字段。

```json
{
  "overview_items": [{"number":"01","title":"章节名","desc":"本章回答的问题"}],
  "cards": [{"title":"卡片标题","subtitle":"可选短标签","body":"具体解释","items":["短要点"],"conclusion":"可选结论","icon":"i-carbon:idea","tone":"blue","footer_tag":"可选标签","footer_tone":"blue"}],
  "left_items": [{"title":"职责","body":"解释","icon":"i-carbon:document"}],
  "layers": [{"title":"层级名称","meta":"模块或边界","tone":"blue"}],
  "list_items": [{"step":"01","title":"步骤","body":"说明","icon":"i-carbon:checkmark"}],
  "points": [{"title":"发现","body":"证据或解释","icon":"i-carbon:idea"}],
  "ranking": [{"index":"1","label":"优先级项","meta":"一句依据","muted":false}],
  "center_items": [{"title":"支撑点","desc":"一句解释","icon":"i-carbon:idea","tone":"blue"}],
  "timeline_events": [{"date":"2026 Q1","title":"事件","body":"影响","icon":"i-carbon:time","tone":"blue"}],
  "steps": [{"title":"步骤","body":"具体动作","icon":"i-carbon:checkmark","tone":"blue"}],
  "phases": [{"phase":"阶段 1","title":"阶段名","icon":"i-carbon:document","tone":"blue","steps":[{"label":"动作","desc":"可选说明"}],"highlight":"阶段结论"}]
}
```

`compare_data`：

```json
{
  "mode":"side-by-side",
  "left":{"title":"方案 A","tone":"blue","icon":"i-carbon:document","items":[{"label":"维度","desc":"A 的表现","highlight":false}],"conclusion":"适用条件"},
  "right":{"title":"方案 B","tone":"green","icon":"i-carbon:document","items":[{"label":"维度","desc":"B 的表现","highlight":true}],"conclusion":"适用条件"}
}
```

`mode` 只用 `side-by-side`、`pros-cons`、`versus`。比较项必须同维度。

`swot_data.quadrants` 必须且只能各包含一个 `strengths`、`weaknesses`、`opportunities`、`threats`。每项使用 `title`、`tone`、`icon`、`items`、`summary`，最后提供 `strategy`。中文演示的象限标题写“优势 / 劣势 / 机会 / 威胁”。

`spotlight` 面板形状：

```json
{"title":"看图要点","kind":"text","icon":"i-carbon:idea","tone":"blue","body":"解释图片支持的核心结论","items":["可选短要点"],"highlight":"可选结论"}
```

`kind` 可用 `text`、`flow`、`matrix`、`steps`。没有图片时可写简短 `placeholder`，有图片则省略。`image` 是单个 `media:<id>`，`images` 是数组；不要把本地路径直接写进蓝图。`side_width` 通常省略。

## 三、图表、图片与主题

### 图表

只把源材料中的结构化数字做成 `chart_focus`，支持 `line`、`bar`、`donut`、`grouped_bar`、`stacked_area`。保持数值与单位准确，不补全数据，不把最大值说成最大增幅，不把相关关系说成因果。

```json
{
  "type":"bar","title":"季度交付量（件）",
  "data":[{"quarter":"Q1","count":12},{"quarter":"Q2","count":19}],
  "encoding":{"x":"quarter","y":"count"},
  "source":"user_input","source_note":"用户提供的经营记录"
}
```

- `line` / `bar` 用 `encoding.x`、`encoding.y`；`donut` 用 `encoding.label`、`encoding.value`。
- `grouped_bar` / `stacked_area` 用 `encoding.x`，并提供 `series:[{"key":"数据列名","name":"图例名"}]`。
- 来源真实为用户材料时写 `user_input`，确实来自工具时写 `tool`；只有用户明确要求示例数据时才写 `llm_generated`，并注明假设。
- `points` 解读趋势、拐点、异常和行动含义，不逐行复述数据。

### 图片

- 只使用用户提供的图片或本任务实际生成并已检查的图片。不得编造 URL、路径、截图内容或 `media:` 编号。
- 把图片复制到 `assets/`，文件名唯一、简短，优先 ASCII，不修改原文件。
- 图片只在 `spotlight` 的 `image` / `images` 中出现，引用为 `media:<id>`。
- 每张图片建立一条 `media.json`；没有图片时写 `[]`：

```json
[{"id":1,"filename":"workflow.png","original_name":"工作流程.png","media_type":"image","mime_type":"image/png","caption":"图片内容的客观说明","description":"图片与当前页结论的关系"}]
```

exe 会补齐包内元数据、生成 `assets.json` 并把图片复制进 `.keynn`。

### 主题与比例

主题合法值：`light-notes`（便签·稿纸）、`light-terminal`（终端·纸）、`light-editorial`（报刊·钴蓝）、`dark-terminal`（终端·墨）、`dark-yellow`（暗·琥珀）、`dark-blue`（暗·星图）。

主题不写入 `.keynn`；PDF 使用命令传入的主题。最终提醒用户在幻述设置中选择同一主题。比例必须在第一张 `cover` 中写 `aspect_ratio`，并与命令的 `--aspect` 一致。

## 四、生成源稿与蓝图

先写 `source.md`，再写 `blueprints.json`。牌组内容必须与源稿一致，封面标题与项目名一致。`source.md` 可使用一个 H1、多个 H2/H3；最终播放以蓝图为准。

写完蓝图后先检查：

- 是 JSON 数组，页数非零，第一页 `cover`，最后 `closing`；每页 `kind`、`title` 合法。
- 没有 Markdown/HTML、制作备注、虚假事实、跨版式多余字段或空占位文本。
- 章节号、总览项、时间顺序、比较维度和图表解读一致。
- `media:<id>` 与 `media.json` 对应，图片真实存在且只用于 `spotlight`。
- 不为形式使用 SWOT、时间线、架构层或图表；内容不适合就换普通版式。

## 五、用单个 exe 打包并验收

按以下顺序找到 Windows 可执行文件：

1. 环境变量 `HUANSHU_DECK_EXE` 指定的完整路径；
2. 与本 skill 文件同目录的 `huanshu-deck.exe`；
3. 仓库中的 `dist-package/huanshu-deck.exe`；
4. 仅开发时使用的 `target/release/huanshu-deck.exe`。

都不存在时，明确说明缺少 `huanshu-deck.exe`，不要退回在线下载、临时编译或旧 Python 流程。

先用 `--help` 确认工具可运行，再执行：

```bash
"<huanshu-deck.exe 路径>" "<工作目录>" "<项目名>" \
  --aspect "ratio_16x9" --theme "light-editorial"
```

该命令一次完成：输入检查 → `.keynn` 与 `assets.json` → 隔离沙箱真实导入 → 严格契约 → 正式 PDF → `preview/` 逐页 PNG。成功时输出：

```text
KEYNN=<项目包路径>
PDF=<PDF 路径>
PREVIEW=<逐页预览目录>
SLIDES=<页数>
PAGES=<渲染页数>
OVERFLOWS=0
MISSING_ASSETS=0
OK=real import + strict contract + PDF + PNG
```

只有进程退出码为 0、页数一致且溢出和缺图均为 0 才能继续。工具只在当前作品目录创建本次专属沙箱并自动清理，不使用真实幻述项目库。

## 六、失败处理

普通 ZIP 检查或 JSON 解析不能代替上述验收。出现错误时修正源文件，再用同一条命令完整重跑：

- `first slide aspect_ratio`：让命令 `--aspect` 与首页蓝图一致；
- `media` / 素材读取错误：核对 ID、唯一文件名、`media.json` 和 `assets/` 文件；
- `第 N 页` 契约错误：删除多余字段或修正字段类型、枚举与必填项；
- `OVERFLOW`：删减重复文字、缩短标题或拆页；
- `MISSING_ASSET`：修正素材文件、引用或格式，不能接受占位图；
- 页数不一致：视为溢出或渲染异常，不能当成成功。

不要删除校验、绕过错误、改成未知版式或接受占位页来“修好”失败。

## 七、逐页视觉验收

exe 已生成 PNG，无需调用 `render_fixture`。使用 `ReadMediaFile` 分批实际查看**每一页**，不能只看 PDF 文件大小或终端的零溢出。检查：

- 标题和正文是否可读，有没有孤字换行、异常空白、拥挤、遮挡、截断或不平衡；
- 卡片是否重复，列表是否平行，叙事是否连贯；
- 对比项是否同维度，流程方向和时间顺序是否正确；
- 图表分类、数值、单位、图例和解读是否一致；
- 图片是否正确、清晰、裁切合理，侧栏是否真正解释图片；
- 封面、总览、章节页、正文、结尾是否形成统一而非单调的视觉节奏。

发现问题就修改 `blueprints.json` 或素材，用同一条 exe 命令重新打包、严格验收、渲染 PNG 并复查受影响页面。最终必须重新确认整副牌组零契约错误、零溢出、零缺图。无法完成的检查必须明确报告，不能写“已完成”。

## 八、交付

最终回复提供：

- `.keynn` 链接（主交付物，可在幻述首页导入）；
- PDF 链接；
- 页数、比例和 PDF 渲染主题；
- 实际完成的验证，例如“真实沙箱导入、严格契约、Typst 渲染、逐页 PNG 检查；0 溢出、0 缺图”；
- 提醒在幻述「设置 → 外观与字体」中选择同一主题；`.keynn` 本身不保存主题。

只有用户要求时再提供预览目录或 `blueprints.json` 链接，不在回复中粘贴整份蓝图。若任何验证未通过，主交付物不能宣称为最终完成版。
