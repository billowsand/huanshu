# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.0] - 2026-12-02

### 新增
- **独立播放器 `huanshu-player`**：与编辑器同一个 crate 的第二个可执行程序，只读播放
  PDF 与 `.keynn`（含加密包，弹密码框）。打开即全屏，`←→`/空格/PageUp/PageDown/Home/End 翻页、
  点舞台翻页、触摸滑动、胶片条跳页、`F` 全屏、`Esc` 先退全屏再回首页；首页有最近打开、支持拖入文件。
  三种铺法：等比（黑边）/ 拉伸铺满 / 补边。PDF 的拉伸直接在各向异性光栅化里完成
  （`render_into` + `Affine`），字不变糊。主题只作用于播放器外壳，
  `.keynn` 因为是源数据，换主题会重新渲染幻灯片。设置存 `<数据目录>/player.json`，不碰数据库。
  打包：`scripts/package-native.ps1 -Player` 出便携 exe 与 `HuanshuPlayer_<版本>_x64-setup.exe`
  （独立产品键与安装目录，可与编辑器并存）。
- **播放器字体设置**：首页、播放控制条或 `--fonts` 打开，覆盖界面 / 标题 / 副标题 / 正文 /
  注释 / 数字 / 代码 / 数学 / 兜底字体；存 `player.json` 并立即重渲 `.keynn`，PDF 内容不受影响。
- 表格页 `table_focus`：文稿里的 GFM 管道表格按位置挂到 H2/H3，短正文随文本页、长正文单独成页；
  带表格的页固定 `table_focus`（左侧解读要点 + 右侧表格卡），表格数据由代码从 page plan 挂载，
  模型只写解读要点，repair 不能改写或丢掉表格。表格页不能转换成图文页。
- **引文页 `quote_focus`**：文稿里的 Markdown 引用块（`>` 行）在带署名（`——` 开头）或被成对引号包住时
  解析成引文，按位置挂到 H2/H3；带引文的页固定 `quote_focus`（左侧解读要点 + 右侧大字引文卡），
  引文数据由代码从 page plan 挂载，模型只写解读要点、不能改写或替换引文，repair 与兜底都保留原引文。
  不带署名/引号的引用块仍按提示框留在正文。引文页不能转换成图文页。
- **幻灯片元素层与版式解耦**：一页改为「页面字段 + `layout` + `elements[]`」。15 类元素
  （`stats` / `chart` / `table` / `quote` / `media` / `cards` 五种 variant / `list` / `timeline` / `steps` / `phases` /
  `compare` / `swot` / `layers` / `panels` / `example`）各自有独立的 Typst 渲染器与 v2 契约；
  四个内容骨架 `full` / `split` / `stack` / `grid` 负责把元素串起来，22 个旧版式保留为命名骨架。
  预设版式与元素的对应关系集中在 `layout_map.rs`，校验会拒绝预设读不到的元素与错 slot。
- **v2 数据模型与无损迁移**：`slide_v2` 模块提供 v1↔v2 互转、整副迁移与 v2 契约；数据库统一存
  `layout + elements[]`，读侧自动投回旧扁平字段。22 页 fixture 迁移前后渲染逐页 PNG 字节相等。
- **编辑器元素组合**：第三步可新建「组合页」，切换骨架、增删/上移下移元素、编辑 15 种元素的列表表单；
  `chart` / `compare` / `swot` / `media` 的 payload 仍走高级 JSON。v2 页可直接保存、预览、导出。
  元素带 slot 选择器（主区/侧栏/上方/下方），切换骨架按骨架重新分配；`grid` 一格一元素；
  元素的默认 payload 与表单映射在 core（`slide_v2::default_element` / `editor_schema::element_form_spec`）。
- `v2-combos.json` 组合 fixture：整幅卡片、图表+解读、表格+解读、引文+解读、数字+图表、四宫格数字。

### 变更
- 演示（播放器与编辑器一致）的左右翻页箭头只在指针贴到屏幕左/右边缘那一小块时出现，
  平时不再压在幻灯片内容上；点击该区域翻页，其余位置点击仍是下一页。
- 导出、缩略图、演示、编辑器预览统一走 v2（`prepare_export_values` 末尾 `migrate_deck`）。
- `content-load` 跳过 `schema/layout/type/slot/variant`，`elements` 只按子项计数，迁移不改变字号。
- 元素渲染器拆到 `typst/elements/`，图片占位/contain/宫格合并到 `typst/lib/media.typ`。
- 预先保留的 22 个版式不再直接绑定字段：`frames/preset.typ` 从元素还原扁平字段后复用旧版式。

### 未做（按「先预设、编辑器自由组合」的确认）
- 生成端仍产出 22 个预设（落库前迁成 v2），尚未让模型直接规划元素组合。
- 元素专用表单已覆盖 cards / stats / list / timeline / steps / phases / layers / panels / media / example /
  compare / swot；`chart` 的 `chart.data` 仍走高级 JSON（标题有表单）。

### 新增（既有）
- **数字看板版式 `stat_board`**：一页由 3-6 个数字撑起（左大数字、右说明/出处，块按页面高度拉伸，
  16:9 两列、32:9 两列、48:9 三列）。`SlideBlueprint.stats` 承载 `value / unit / label / note / tone / icon`，
  值必须是数字（`normalize` 丢弃名称、编号类伪数字）。生成侧 `is_figure_page` 把「要点多数是数字、无配图、
  模型选了卡片网格」的页改成数字看板，理由写进布局分配日志。
- **每页落点 `takeaway`**：`enrich` 为每页写一句话，渲染成页面底部的结论带（左侧 primary 细线），
  与页脚合成一条底部带；`content-page` 用 `place` 放在定高块里，正文再高也不会把页脚挤到第二页。
- 内容提示词按字段写宽屏填充：卡片一句正文 + 3-4 条要点 + 结论，`stat_board` 只输出 `stats`；
  `takeaway` 要求一句话、不重复标题。

### 修复
- 播放器渲染失败页不再每帧重试、错误会显示并提供 `R` 重试；打开 PDF / `.keynn` 改为后台执行，
  首页显示「正在打开…」。
- 播放器 `.keynn` 统一按项目比例定舞台、打开时只迁移一次牌组，翻页不再整副克隆；字体从
  `player.json` 读取并在切换时重渲。
- 长标题封面（16:9）第二行只剩两三个字（宽屏封面此前已用 `balanced` 处理）。
- 5 张卡片 3+2 的末行整张卡片文字被居中（`align(center, row)` 会继承进卡片）。
- 模型输出 `"tone": null` 时整副牌组编译失败（`tone-of` 现在回落到 neutral）。

### Changed
- **宽屏内容改为「字段形状」**（`generator/slides.rs` 的 `canvas_rules`）：卡片 `body` 只留一句（≤50 字），
  另加 3-4 条 `items` 与一句 `conclusion`；section_intro 预览卡两句、media 要点两句。原来「每段 2-3 句」
  的写法在 32:9 上会生成一列长段落、卡片下半截空着。
- **封面不再盖模型章**（`planning::assemble_slides` / `make_closing_slide`）：标题带竖线时拆成「眉题徽章 +
  正题」，副标题改用章节名（最多 5 个）；结尾只留 `Q&A` 徽章。原来封面上是模型名与「由 … 分阶段生成」。
- **卡片行居中改用 `pad`**（feature_grid / outcome_grid / center_grid）：`align(center, row)` 会把对齐继承进
  每张卡片，末行整张卡片的标题、正文、条目都被居中。
- **`tone-of` 容错**（`lib/components.typ`）：卡片 tone 为 `null`（模型偶尔输出）或未知值时回落 neutral，
  不再让整副牌编译失败。
- **宽屏封面标题按 `balanced` 折行**；**media 文字栏在宽屏可放大到 1.3 倍**填满高度。

### Changed
- **宽屏（32:9 / 48:9）版式重做标题带**：`content-page` 不再把标题放进左侧 28%（48:9 为 22%）一栏，
  而是用横跨整页的标题带（章节号 + 标题在左、副标题当断言右对齐、一条细线），正文拿到整页宽度；
  同样高度下卡片从两列半变成四列。`media` 也不再传 `lead: false`，与其他版式共用这条标题带。
- **稀疏页会长大**：新增 `fit-page`，宽屏把 `fit-height` 的拟合上限抬到 `wide-fit-max = 1.5`，
  卡片、内边距与间距一起放大到填满高度；16:9 的 `max` 仍为 1，几何不变。
- **宽屏封面改海报式构图**：标题块在左，右侧一条装订线 + 描边页码；16:9 仍是居中版。
- **`center_grid` 宽屏改标题带 + 整宽磁贴**：≤4 张一行、5 张一行、6 张 3+3、更多 4 列，末行居中；
  `feature_grid` 宽屏 ≤4 张一行，更多时 32:9 三列、48:9 四列。
- 新增 `fixtures/wide-stress.json`：长标题、长副标题、五张磁贴的宽屏目检输入。

### Added

- **文稿配图自动生成图文页（32:9 / 48:9 优先）**：文稿里的 `![说明](media:12)` / `![说明](figure/x.png)`
  由解析器收进页面计划（图片行与紧随的斜体图注都不进正文），有图页在规划阶段**强制 `media` 版式**，
  图片与图注由代码挂载，模型只写解读要点。构图按图片**像素尺寸**算：`media_placement::choose_layout`
  比较 right / left / top / bottom 里图片的实际显示面积（contain、位图不放大），无文字用 `gallery`，左右并列时按页序交替；
  `media.typ` 再按“所有图并排的自然宽度”把图片栏夹在 16%–72%，竖截图不会塞进固定 8/12 的图片区留一大片空底，
  文字区变宽时要点自动排两栏。图注会去掉来源括注、在标点处收住（不加省略号）。
  `generate_deck` 示例把文稿里的本地图片导入素材库、改写成 `media:<id>`，有 H3 时自动按“H2 章节 / H3 页面”生成。
- **目录页页脚说明章节层次**：`提纲总览` 的页脚由原来的“先由模型拆页…”改成「N 个部分：章一、章二…」，
  与 `section_intro` 章节导览一起构成一层架构目录。
- **32:9 / 48:9 宽屏内容与双栏组合**：宽屏页不再把 16:9 的版式直接拉宽。生成时按比例要求更多内容
  （32:9：4-6 张卡片 / 4-6 个要点 / 4-6 步、每条正文 2-3 句；48:9 再高一档），enrich 的 `key_points`、
  normalize 与 validate 的数量上限一起放宽；版式侧把标题、章节号、副标题挪进左侧 28%（48:9 为 22%）的
  标题栏，正文占剩余整宽整高，一页读起来像两个 16:9 面板并排；宽屏另乘 1.12 / 1.2 的字号系数。
  分版式重排：`section_intro` 改成整宽章节议程（一列，超过六项两列）、`center_grid` 左标题右磁贴、
  `feature_grid` / `outcome_grid` 超过三张换行成两排（末排沿用上排列宽并居中）、`section_list` 四项以上排两列、
  `split_layers` 层级条按整页高度平分（放不下时报溢出，不再静默裁切）、`chart_focus` 图表占三分之二、
  `step_flow` 宽屏保持横向（生成上限四步，每张卡仍有约 400px）；宽屏页脚居中在正文列下。
  **长度预算也按比例放宽**（正文 72 → 112 / 152 字、层级说明 36 → 72 / 108 字、目录标题 18 → 24 / 30 字等），
  否则提示词要求的 2-3 句会被 `normalize` 截成省略号。旧 16:9 页面渲染与截断行为逐字不变。
- **按页插入素材 + 新「图文」版式**：生成期不再由视觉模型猜每张素材该放哪一页；用户在第三步选中目标页
  （封面算第 1 页）从素材库插入图片，素材写成页面上的 `media_items`（引用 + 图注），随页移动/删除。
  新 `media` 版式支持文字左/右/上/下、纯图、主图+缩略六种相对位置，图片区按 1 / 2 / 3 / 4 张分别构图
  （单图、双列、左一右二、2×2），5–6 张用 3×2；多图也可拆成「一张一页」。旧 `spotlight` 页与旧牌组保持原样。
  生成、单页重试与反馈修复都不再读写 `preferred_assets`，`media_match` 模块删除；素材库删除不再静默改牌组。
  顺带修复 `AssetCatalog` 只收前 24 张素材、第 25 张起被判缺图的问题。
- **手动素材的防丢确认**：「开始 AI 生成 / 重新生成全部」在牌组里有已插入素材时先弹确认（重新生成会整副替换、
  素材与图注一起丢失）；「转换本页」前在选择框里写明会保留什么、丢什么（原卡片收成最多 4 条要点）；
  旧 `spotlight` 页也能转成图文页（主图 / 图集迁入 `media_items`）。
- **设置页可重新构建图标向量缓存（原生版）**：`存储与缓存 → 图标向量缓存` 在缓存已就绪时按钮变为「重新构建」，
  调用新增的 `huanshu_core::services::generation::rebuild_icon_embeddings`，无视现有缓存重新嵌入全部图标
  （以前缓存就绪后按钮固定为「缓存已就绪」且禁用，只能去删库/换模型才能重建）。旧向量在嵌入成功前一直可用，
  服务不可用、模型填错等失败不会破坏原有缓存；首次初始化与换模型后的初始化入口不变。
- **图标向量构建显示真实进度**：初始化 / 重新构建的对话框与首次向导的「初始化向量库」步骤显示进度条、
  百分比和「正在向量化图标 N / 总 M」计数。core 的 `embed_with_progress` 在每批（含自适应缩小后的批次）
  成功后回报 `(done, total)`，前端经通道在界面线程更新，不再只有不确定的转圈动画。

### Fixed

- **改名等操作不再把幻灯片比例改掉**：比例有三个来源（项目列、第一步附加信息、页上的 `aspect_ratio`），
  优先级不一致时「改名 / 改文稿」触发的自动保存会把错误比例固化进库。四处一起修：
  `.keynn` 导入恢复 `Project.aspect_ratio`（项目列 + 第一步附加信息；老包缺字段时从牌组第一张推断，
  以前导入宽屏牌组后界面按 16:9 兜底、一改名就把 16:9 写进库）；第一步的比例下拉把列与附加信息**一起**写
  （以前只立刻写列，800ms 防抖前退出会留下旧附加信息，下次打开被它盖回去）；第 2 步看板比例缺字段时
  回落项目比例（以前落 16:9，宽屏旧牌组的卡片形状与缩略图对不上）；单页重试 / 「选择重试布局」的比例
  兜底链加项目比例、新建一页继承上一页的 `aspect_ratio`（以前缺字段的页重试后被写死 16:9）。
- **`accent` 不再把色调词当标题行**：`center_grid` 的 `accent` 是第二行标题（展示文字），模型偶尔写成
  `blue`，页面会多出一行 “blue”；`normalize` 现在把 `blue/green/amber/red/…` 这类 tone 名丢掉。
- **副标题、层级说明、图注不再甩省略号**：超长时在标点处收住（`cut_at_clause`），只有正文仍用省略号；
  配合宽屏长度预算，32:9 讲稿 25 页零省略号。
- **图标向量嵌入按服务端的批量上限自动缩小批次**：部分 OpenAI 兼容服务限制 `/v1/embeddings` 单批条数
  （DashScope `text-embedding-v3` 返回 400「batch size is invalid, it should not be larger than 10」），
  原来的固定 128 条一批会让初始化/重新构建直接失败。现在首次按 128 条发送，被拒后从错误信息里读出上限
  （读不到就折半）并从同一位置重试；**学到的上限在进程内记住**，后续每次图标检索不再先撞一次 400
  （32:9 长牌组一次生成可省十余次被拒请求）；每个图标仍只嵌入一次、顺序不变。

### Removed

- **删除 Tauri + Vue 版，工程变为纯 Rust**：原生 GPUI 界面功能已全部对齐（逐页清单见 `docs/native/parity.md`），
  旧界面随之删除：`src-tauri/`（Tauri 外壳与命令层）、`src/`（Vue 3 + Pinia 前端）、`package.json` /
  `bun.lock`、`vite.config.ts` / `uno.config.ts` / `tsconfig.json` / `iconify.ts` / `index.html` / `public/`，
  以及 `scripts/package.ps1` 与五个 Playwright 版式校验脚本。**现在只需要 Rust 工具链**：
  没有 Node.js / bun，没有 WebView2，`cargo run -p huanshu-native --release` 直接跑。
  依赖树里 Tauri 归零（`cargo tree --workspace | grep -i tauri` 无输出）。
- **图标资源入库**：Carbon 图标集（Apache-2.0）从 `node_modules/@iconify-json/carbon` 移到
  `assets/carbon/icons.json`，两个 `build.rs` 从这里内嵌（缺文件直接编译失败，不再静默渲染空白图标）；
  exe / `.app` 图标移到 `assets/app-icon/`。CI 与发版工作流不再需要 `bun install`。

### Changed

- **生成事件格式快照测试移入 core**：原先只在 `src-tauri` 单测里的 5 个事件线上格式用例
  （`gen:progress` / `gen:slide_ready` / `gen:error` / `gen:page_status` / `gen:log`）迁到
  `crates/huanshu-core/tests/generation_events.rs`，继续对 `tests/fixtures/generation-events.json` 逐字比对。
- **`AppState.project_dir` 不再特殊处理 `src-tauri` 工作目录**：直接取进程当前目录。

## [0.6.1] - 2026-10-19

### Added

- **导出完整 Typst 工程（原生版）**：首页导出对话框新增第四项「Typst 工程」，把当前项目导出为 **zip** 包；
  解包后是一个完整、自包含的 Typst 工程，可直接 `typst compile main.typ deck.pdf`（Typst 0.15.x）。包内包含
  全部模板/主题/版式、`deck.json`、图片素材、按当前牌组用到的图标与颜色预生成的 SVG，以及说明编译命令、
  字体回退链与目录结构的 README。字体沿用「设置 → 外观与字体」的完整回退链（不做本机已安装字体过滤），
  装在目标系统的字体能够还原应用内排版；缺失字体只会让 Typst 回落并写入结果对话框，不会导致编译失败。
  命令行开关 `--open <id> --export-typst <path>` 便于脚本化验证。

### Fixed

- **导出的 Typst 工程改用相对路径**：模板不再使用 `/deck.json`、`/vendor/…`、`/icons/…`、`/assets/…`
  这类项目绝对路径（图片素材相对 `layouts/` 写作 `../assets/…`）。此前在 Typst CLI 的项目根不是解压目录
  （Windows 上实测 `/vendor` 被解析到 `C:\vendor`）时，编译会报 `file not found at C:\vendor\mitex\specs\mod.typ`；
  现在从任意目录执行 `typst compile main.typ deck.pdf` 都能编译，不需要 `--root`。回归测试
  `the_project_compiles_when_the_typst_root_is_not_the_project_directory`。

## [0.6.0] - 2026-10-17

### Added

- **原生版支持 macOS**：`apps/huanshu-native` 新增 `platform.rs`，平台差异集中在这一处——macOS 菜单栏与
  ⌘Q / ⌘H / ⌥⌘H / ⌘M 快捷键、文件对话框走 GPUI 的异步 `prompt_for_paths` / `prompt_for_new_path`
  （不再用同步 rfd 的模态循环）、「Ctrl/⌘ + 键」统一按平台取修饰键与显示文字。默认字体按平台区分
  （macOS：苹方 / STIX Two Math / Menlo、Monaco，Typst 兜底链末尾加冬青黑体 / 黑体-简 / 宋体-简），
  系统字体枚举在非 Windows 平台走 fontdb。新增 `scripts/package-native-macos.sh`：构建 universal
  （arm64 + x86_64）`.app`，ad-hoc 签名（可用 `HUANSHU_SIGN_IDENTITY` / `HUANSHU_NOTARY_PROFILE`
  换成 Developer ID 签名 + 公证），产出 DMG 与 zip。
- **keynote 样本**（`keynote/`）：28 页的产品发布演说，以幻述自己的工程格式交付（`.keynn` 项目包 +
  Typst 原生排版 PDF + 逐页位图），报刊·钴蓝主题、18 种版式与五种图表全覆盖。

### Changed

- **发布流程只出原生版**：`release.yml` 移除了 Tauri（tauri-action）与前端 dist 两个 job，Release 只含
  Windows（NSIS 安装包 + 免安装 exe）与 macOS（DMG + zip）的原生产物；发布说明由
  `.github/release-notes.md` 在创建 Release 时直接写入。CI 的测试矩阵去掉 Linux，只在 Windows 与
  macOS 上跑，并移除了只服务 Tauri 版的前端构建 job。

## [0.5.1] - 2026-10-16

### Fixed

- **原生版现在随 tag 一起发布**：`.github/workflows/release.yml` 增加 `native-windows` job——在
  `windows-latest` 上装 NSIS（`scripts/package-native.ps1` 找不到 makensis 时只会出免安装 exe，
  CI 上必须先装）、跑同一个打包脚本、把 `HuanshuNative_<version>_x64-setup.exe` 与
  `huanshu-native_windows_x64.exe` 追加到 Release，并用 `.github/release-notes.md`
  重写发布说明（原来只列 Tauri 产物）。这个 job `needs: release`，因为 tauri-action 负责创建
  Release，两个 job 同时创建会撞车。v0.5.0 的 Release 只有 Tauri 产物，本版本起两版并列。
  Linux 的原生版暂时没出：GPUI 在 Linux 上要额外装一堆 X11/Wayland 依赖，先只发 Windows。

## [0.5.0] - 2026-10-16

### Added

- **原生 GPUI 界面**（`apps/huanshu-native`）：用 Rust + GPUI Kit 逐页复刻 Tauri + Vue 版的全部界面——首页、首次向导、设置（外观与字体 / 模型服务 / 生成 / 存储 / 关于）、三步工作流、全屏演示与全览。与 Tauri 版共用同一份 `huanshu-core` 业务内核和同一个数据目录，功能对照表见 [`docs/native/parity.md`](docs/native/parity.md)，逐页审计记录见 `docs/native/audit-*.md`。便签·稿纸主题在原生界面里取样为锤子便签材质：浅木纹桌面、横向金属回形针、稿纸页边与横线，演示与全览铺木纹并给纸张投影。标题栏自绘（品牌、文稿名、窗口按钮、整条拖动区），打开文稿时正中是文稿名（点它改名），三步工作流各栏顶栏同高。支持命令行开关（`--route` / `--theme` / `--quit-after` / `--open <id> --export-pdf`）与截图脚本 `apps/huanshu-native/tools/shots.ps1`，真机验证一律在 `HUANSHU_HOME` 沙箱里进行。打包脚本 `scripts/package-native.ps1` 产出免安装单文件与 NSIS 安装包（与 Tauri 版安装目录、产品名完全分开，互不覆盖）。

- **沙箱数据目录与演示数据**：设 `HUANSHU_HOME` 后数据库、`settings.json`、素材与 `bootstrap.json` 全部落在该目录下（未设置时行为不变）；新增 `cargo run -p huanshu-core --example seed_demo -- <dir>` 建 9 个演示项目（含 60 页长牌组与一次以失败告终的生成记录），供无模型时把界面完整走一遍。

- **原生界面的数学公式预览**：第一步 Markdown 预览里的 `$...$` / `$$...$$` 由 `Renderer::render_formula` 出透明底 PNG 内嵌（按「公式 + 行内/块级 + 颜色 + 字号」缓存，后台出图），坏公式显示红色原文而不是让整页预览失败；显示尺寸按「正文 px × 0.75」折算，公式不会再小一号。

### Changed

- **幻灯片只剩一个渲染器**：删除 18 个 Vue 幻灯片模板与整条 ECharts 管线。屏幕上的每一页幻灯片（生成看板缩略图、演示主画面与全览、编辑器预览）都是 Typst 排版出的 PNG，PDF 也来自同一份排版；图表改由 `typst/lib/chart.typ` 原生绘制（折线 / 柱状 / 环形 / 分组柱状 / 堆叠面积），与已删除的 ECharts SSR 输出逐项对过几何，平均像素差 ≤ 0.43。形式上「所见即所得」不再只是承诺：编辑器预览与 PDF 是同一段代码的两种输出。幻灯片正文不再走 KaTeX（随 Vue 模板一起删除）；Tauri 版第一步的 Markdown 预览仍是 KaTeX 渲染公式，原生界面的同一处改用 Typst 出图。

- **业务逻辑整体下沉到 `crates/huanshu-core`**：生成、存储、导出、设置、编辑器版式表、图表校验、缩略图调度全部移入与界面无关的 crate（`cargo tree -p huanshu-core` 里没有 tauri），`src-tauri/src/commands/*` 只剩「取参数 → 调 core → 转错误」；生成事件经 `CoreEvent` 通道对外发，线上格式由 `tests/fixtures/generation-events.json` 锁定。前端能直接读的规则（编辑器版式表、图表问题文案）改为从 Rust 取，不再各写一份。

- **版式选择改为「逐页候选 + 全局分配」**：2a 阶段每页并发给出 2–3 个候选版式（只看本页适配度），回复由 `candidate_parsing` 逐条宽松解析并按 `layout_rules` 的适用条件表过滤；2b 阶段 `planning::assign_layouts` 用纯 CPU 的确定性算法在候选集合上求最优（Viterbi + 单页交换局部搜索），目标函数为 `Σscore − 3·相邻同款 − 1·隔页同款 − 2·单一版式超出 30% 上限`，结果只取决于候选、与并发数无关；2c 阶段才并发生成内容。LLM 失败或修复到最后一轮时走同一张 `layout_scoring` 兜底打分表，兜底版式同样只从可用版式中选。每次生成的观测文件新增 `02-layout-NN.parsed.json`、`02-layout-assignment.json`、`05-layout-final.json`，另有真机探针 `cargo test -p huanshu-core --lib layout_probe -- --ignored --nocapture`。

- **生成与「当前打开的项目」解耦**：一次生成属于它开始时的项目（`generation_runs.project_id`）——组装落库写那个项目的行，`AppState.blueprints` 只在该项目仍打开时镜像；单页重试的底稿与写回、`get_retry_layouts`、`get_generation_deck(project_id)` 都按运行所属项目判断。用户中途打开了别的项目时，结果不会再被旧项目的牌组覆盖。原生界面的生成状态提升为应用级的 `GenerationStore`（原版 pinia store 的对应物），页面来去不影响在途生成。

- **第三步编辑写入 store**：编辑器的改动经 `WorkflowPage::commit_deck` 落到模型 → `GenerationStore::set_deck` → 落库，避免单页重试完成后用旧牌组盖掉用户刚做的编辑。

- **界面细节**：三步工作流栏顶栏统一 64px；标题栏显示文稿名并支持点击改名；主题浮层在原生界面里跟随主题换色；PDF 导出报告逐条列出缺失图片（页码 + 引用 + 原因）与占位页。

### Fixed

- **原生界面真机验收（LM Studio 实际生成）发现并修复的问题**：失败页自动重试的活锁（无限请求编译不过的牌组）、跨窗口共用缓存键导致的图串页、启动时把路由改写到未建好的 shell、设置读失败时静默回退默认值（改为报错并阻止保存）、长表单把「应用」按钮挤出可视区（固定底栏）、第三步选中页下标在切换步骤后丢失、删除项目时留下模型残片；只读查看器阶段实测（release，5 分钟每 100ms 翻一页）工作集稳定在 385–412 MiB。

### Documentation

- **README 全面更新**：改用真实截图（`docs/screenshots/`），修正已过时的描述——版式选择改为候选 + 全局分配、图表与公式改为 Typst 原生、项目结构改为当前 workspace 布局（两套界面 + 两个 crate）、补上原生界面的运行与出包方式。
- 原生界面对照表 `docs/native/parity.md`、逐页审计 `docs/native/audit-*.md` 与设计文档 `docs/design/*` 随本次发布同步更新；`CLAUDE.md` 记录渲染与迁移的现状。

## [0.4.0] - 2026-10-14

### Added

- **原生 PDF 导出（内嵌 Typst）**：新增 `slide-typst` crate，在进程内用 Typst 把蓝图直接排版成矢量 PDF，不需要浏览器或外部 CLI；编辑器预览栏的「导出 PDF」与首页导出弹窗的「PDF 文档」走同一流程，导出的是当前**已应用**的牌组（与预览、演示一致），完成后可一键在文件管理器中定位文件。18 种模板 × 6 个主题全部移植，尚未移植的模板渲染为「Typst 版式尚未实现」占位页而不是丢页；结果弹窗列出占位页、内容放不下被裁切的页、缺失的图片，以及主题 id 不受支持时的回落提示。一页幻灯片恰好对应一个 PDF 页面：内容先按实测二分缩放（下限 0.4×），仍放不下才裁切并如实报告；图片沿用生成时同一套引用规则解析（项目 `figure/`、`public/` 与素材库 `media:<id>`），编译前逐张完整解码校验（BMP 转 PNG、SVG 校验），单张坏图或缺失文件只在对应位置显示占位图，不会让整份导出失败。模型输出的文本一律按纯文本渲染，绝不作为 Typst 标记求值。

- **报刊·钴蓝主题**（`light-editorial`）：取样自报刊/杂志版式——暖米白新闻纸、近黑墨色、唯一强调色钴蓝，无阴影、无圆角；卡片在屏幕上打开成「上方一条细线」的报刊分栏，标题落在 2px 墨色线上，副标题为浅蓝带，封面/结尾徽章为实心钴蓝标签，页面顶部一条钴蓝色带。封面与结尾标题在第一个全角逗号/冒号（或破折号、竖线）后断开，后半句换行并改用钴蓝（双色大标题，屏幕 `src/utils/titleTail.ts` 与 PDF `title-tail` 同一规则，其他主题无视觉变化）。PDF 导出同步支持（第一期沿用终端主题几何，卡片保留细线全框），应用界面配色随主题切换。

- **数据图表页（ChartFocus）**：Markdown 正文新增 ` ```chart ` 围栏块携带图表数据（line / bar / donut / grouped_bar / stacked_area），归属所在 H2/H3 小节；正文较短时每小节首图与文字同页生成「要点解读 + 图表」版式，正文较长时文字页与图表页拆成两页，多图自动各追加一页；带图表的页固定使用 `chart_focus`（不经 LLM 选版式，也不会在 repair 中被换掉），图表数据由代码从文档原样挂载、模型只写解读。图表渲染单一实现（`buildChartOption`，ECharts）：webview 直接挂载，导出 PDF 时在 webview 内 SSR 出 SVG、经 asset 管道（`chart:<页码>`）嵌入 typst，双端一致；导出前先由 typst 测量每张图的绘图框与字号比例（`pdf_chart_boxes`），SVG 按实测尺寸渲染、在 PDF 中 1:1 落位，图表字号随 `--type-scale` 与其他文字一起缩放；Rust 侧修正 SSR SVG 里 font-family 的裸引号后经 usvg 校验。5 套主题新增 `--chart-*` token（palette/grid/axis），配色随主题切换（屏幕上切换主题/字体会即时重绘）。Step3 编辑器可直接编辑图表数据 JSON（与生成端同一套校验）。
- **第 18 种幻灯片模板** `chart_focus`：布局规则、评分、schema 提示词、校验（chart 必填、type/encoding 合法、数值列必须为数字；数据错误在解析 Markdown 时直接报给用户，不进入 LLM 修复）、Step3 编辑器字段（要点列表 + 图表标题）全部接入。
- **行内数学公式**：蓝图文本中的 `$...$` / `$$...$$` 现在会真正渲染——屏幕与预览由 `src/utils/richText.ts` 用 KaTeX 输出 HTML（白名单标签只输出裸标签，属性一律丢弃，结果进 `v-html`），PDF 由 `crates/slide-typst/src/math.rs` 经 mitex 转成 Typst 数学后在 `rich()` 里 `eval`。三处定界规则（前端、生成侧 `generator/utils.rs` 的公式保护、PDF 侧）保持一致：`$$` 块可跨行，`$` 内联不跨行且首尾不得为空白，`$` 后紧跟数字不算闭合，`\$` 为字面美元号；输入里的哨兵字符会先清除，防止伪造公式段注入 Typst 代码（有单测）。Typst 的 `eval` 出错无法捕获，导出前先用 `math-check.typ` 一次性试编译全部公式，失败的公式退回原文显示；内嵌的 mitex spec 在 `standard.typ` 打了本地补丁（上游 xarrow 依赖 Typst 已删除的 `style()`，且为 GPL-3.0，故不 vendor）。

### Fixed

- **PDF 终端主题章节号位置**：终端主题下的小号章节号保持 CSS 的 `top: 16px; right: 32px` 盒位（内容角上方 21px、右侧内缩 5px），不再与页面标题齐平，也不再被 `section_intro` 的卡片压住。
- **PDF split_layers 标题被长副标题挤扁**：改为按实测宽度等比收缩（等价 CSS `flex-shrink`），不再用会让右侧先取走整个自然宽度的 `(1fr, auto)` 网格，长 meta 不会把标题挤成一字一行。
- **PDF 主题回落提示**：主题 id 不受支持而回落到便签·稿纸时按警告列出，不再显示为正常的绿色对勾。

## [0.3.0] - 2026-10-11

### Added

- **素材库图片参与生成**：素材库图片（`media:<id>`）现在与项目 `figure/`、`public/` 文件一起构成生成时的素材目录，enrich 与内容生成提示词会带上图片的图注与宽高比，`preferred_assets` 也接受素材库引用，`spotlight` 布局不再因为看不到素材而被整体跳过；幻灯片缺少图片时会用页面规划选中的素材兜底填充。
- **图片尺寸元数据**：导入素材时从文件头读取像素尺寸（新增零依赖 `image_size` 模块，支持 PNG / JPEG / GIF / BMP / WebP / SVG）写入 `media_assets.width`/`height`，素材列表显示尺寸；`.keynn` 导出/导入携带宽高，旧包回退到解析还原后的字节。
- **图文配对**：新增「图 → 文稿」配对阶段，把分页大纲与每张素材图片一起交给多模态模型，判断这张图适合放在哪一页、在该页起什么作用，并产出带文稿语境的图注；结果作为该页 `preferred_assets` 的种子和提示词中的「Matched to this page」推荐，图注回写素材库，配对明细输出到调试目录 `00-media-match.json` 并记入生成日志。未配置多模态模型时自动跳过，行为与旧版一致。

- **失败页手动重试**：生成详情新增“重试这一页”，弹框选择可用布局后使用原文重新生成、校验并保存单页；其他页仍在生成时先排队，保留人工所选布局，支持再次失败后继续重试。保留兜底页和错误状态，可手动前往编辑；存在失败页时不再自动跳转。

- **便签·稿纸主题**：新增「便签·稿纸」，应用界面取样为暖棕控制件 + 浅木色底 + 米色稿纸卡片（木纹纤维来自新增的 `src/themes/notes-wood.svg`），幻灯片统一渲染为带竖向装订线的单横线稿纸；标题、标签、步骤点等复用既有配色变量，预览、缩略图与播放共用样式。

### Changed

- **设置页重构**：改为左侧分区导航（外观与字体 / 模型服务 / 生成设置 / 存储与缓存 / 关于与帮助），所有改动先落在草稿上，
  与基线逐项对比后才会保存，未保存时给出提示；三个模型服务合并为页签切换，可逐个「测试连接」并显示耗时与状态徽标，
  模型名支持从服务拉取或手动输入；主题改为色块选择并按深浅分组；字体面板新增幻灯片 / 界面两套预览与「统一字体」开关。
  样式表拆分为 `src/views/settings.css`。
- **系统字体选择器**：改为受控弹层，打开时才懒加载系统字体；支持关键词过滤、常用字体置顶、方向键与 Home/End 导航、
  焦点陷阱，并可直接「应用到全部角色」。`font-sample` 样式收回到 `.font-preview`（`notes-studio.css`）。
- **设置页跟随应用主题与界面字体**：设置页与字体选择弹层不再写死一套浅绿配色（也不再强改标题栏）和微软雅黑，
  颜色全部取自各主题的 `--studio-*` 变量、文字使用「界面」字体，点主题或改界面字体即整页实时预览；主题选择改为平铺全部 5 个主题，缩略图用各自主题的真实配色绘制；
  主题清单收敛到 `src/themes/catalog.ts`，`main.ts`、`ThemeToggle` 与设置页共用。
- **设置页交互**：有未保存更改时离开会弹窗询问（保存并离开 / 放弃 / 继续编辑），不再静默丢弃草稿并回滚预览；
  支持 Ctrl+S 保存；服务状态徽标区分已连接 / 失败 / 测试中；最小字号由 9–11px 提到 12px，文字链接改为按钮。
- **幻灯片字体角色修正**：字体角色规划表（`src/themes/typography.css`）此前只覆盖一部分类名，并把「标题」
  错归到标签组（`issue_stack` 卡片标题），有的文字干脆没有任何角色——`feature_grid` 卡片标题、`swot` 象限标题、
  `process` 阶段标题等退化成界面字体，时间轴日期与步骤序号借用代码字体、卡片正文借用标签字号类。
  现在 6 类角色覆盖全部 17 个模板：默认角色改为正文（漏归类只会退化成正文，不再掉进界面字体），
  新增 `.slide-font-{title,subtitle,body,caption,number,code}` 逐元素钩子，`src/style.css` 里标题、封面副标题、
  章节号、脚注的 `--font-sans`/`--font-mono` 改为对应角色变量，模板中已被覆盖成死代码的 `font-mono`/`text-mono` 一并清除。
  各角色分组统一限定在幻灯片容器内、特异性一致，Studio 页面列表（`SlideCard`）里的 `.slide-title` 不再被换成标题字体；
  `terminal.css` 对幻灯片标签的 `font-mono`（恒被覆盖）改为只调字距；Process「关键动作」计数归入数字、SWOT 策略结论归入正文。

### Fixed

- **单页重试卡死**：单页重试要求整副幻灯片同时通过校验才肯保存，两页以上有问题时任何一页都重试不过去，
  修好的那页也被丢弃；而只在最终校验阶段出错的页面根本没被标成失败，界面上无从重试。现在最终校验失败时，
  逐页记录 `page_error` 并推送失败状态（`ValidationIssue` 新增 `slide_index`）；单页重试只要该页自身通过就写入，
  整副通过校验后才把本次生成记为完成，否则返回剩余问题（`RetryPageResult`）并把仍有问题的页标为可重试。
  封面、目录、结尾的问题会单独提示需整副重新生成或手动编辑。
- **放映残留任务栏黑边**：窗口处于最大化时开始放映，tao 会把无边框窗口的客户区按显示器工作区裁剪（`WM_NCCALCSIZE`），
  即使 WebView 已进入全屏，屏幕底部仍留出任务栏高度的黑条。现在进入放映前先记录并取消最大化，退出放映
  （含直接卸载组件、用户按 Esc 或拒绝全屏）时先退出全屏再恢复最大化。配套补充 `core:window:allow-set-fullscreen` 窗口权限。
- **流程页步骤说明被截断**：`WorkflowView` 的侧栏描述类名 `.step-desc` 与 `Process` 幻灯片的步骤说明同名，全局样式让幻灯片文案被限宽省略号截断；改为 `.steps-nav .step-desc` 只约束侧栏，幻灯片内步骤说明恢复完整换行。新增 `scripts/check-notes-theme.mjs` 与 `check-slide-layout.mjs` 的 Process 换行断言守护该回归。

### Removed

- **四套亮色主题**：删除「亮·蓝图」「亮·翠绿」「亮·晨曦」「亮·多巴胺」及其 slide/studio 变量块；
  `localStorage` 中残留的旧主题 id 启动时自动回退到「暗·琥珀」。剩余主题：暗·琥珀、暗·星图、暗·极光、终端·墨、终端·纸。
- **「暗·极光」主题**：删除「暗·极光」（`dark-glass-blue`）及其幻灯片、界面两组变量块；
  `localStorage` 中残留的 `dark-glass-blue` 启动时自动回退到「暗·琥珀」。剩余主题：暗·琥珀、暗·星图、终端·墨、终端·纸、便签·稿纸。

## [0.2.0] - 2026-10-10

### Added

- **字体与个性化**：设置页新增字体面板，界面 / 标题 / 副标题 / 正文 / 注释 / 数字 / 代码 七类角色可各自指定字体，
  支持按中文名或英文名搜索本机字体（Rust 侧用 DirectWrite 枚举系统字体族）、一键应用到全部角色与恢复默认，
  修改后实时预览，保存失败会回滚。字体偏好持久化到 `settings.json` 与数据库，旧配置缺 `fonts` 字段时默认微软雅黑。
  幻灯片组件同步补充 `slide-subtitle` / `slide-number` / `slide-footnote` 等语义类，使主题与字体角色解耦。

- **终端明暗主题**：新增「终端·墨」与「终端·纸」，应用界面与全部 17 种幻灯片模板统一使用暖黑 / 纸白底色、细线边框、近直角卡片和等宽标签；预览、缩略图与播放共用样式。

- **模型服务 SOCKS5 代理**：大语言模型 / 向量模型 / 多模态模型可各自启用 SOCKS5 代理，
  支持用户名密码认证（支持 `socks5://` / `socks5h://`），模型域名由代理解析；
  代理不可用时返回错误而不回退直连。旧 `settings.json` 无 `proxy` 字段时默认关闭。

### Fixed

- **Spotlight 面板条目上限**：`normalize` 对每个面板的 `items` / `steps` 收口为最多 4 项（原先无上限），
  与 FeatureGrid / IssueStack 既有的 `card.items.truncate(4)` 保持同一内容规范。

- **标题按词换行**：全部幻灯片主标题使用 Rust jieba 分词，保持词语与标点完整，均衡多行长度，并保留手动换行，避免长标题末尾单字孤行。

- **卡片跨卡对齐**：FeatureGrid / OutcomeGrid / StepFlow（水平）改用 CSS subgrid，同一行的图标、标题、正文、标签
  按行轨对齐，可选字段不再把后续区块顶位移；首行元素去掉多余的顶部间距。

- **修复生产构建产出无法启动**：`src-tauri/Cargo.toml` 补回标准 `[features]` 段
  （`custom-protocol = ["tauri/custom-protocol"]`），否则 `cargo build --release`
  编出的二进制处于 dev 模式、不内嵌前端资源，运行时去连 `http://localhost:5173`，
  双击后只有 `ERR_CONNECTION_REFUSED`。

### Changed

- **幻灯片字号整体放大并逐页自适应**：全部幻灯片字号改由 `.slide-shell` 上的 `--type-scale` 统一驱动（默认 `1.25`），
  正文由 18px 提升至 22.5px（占画布高度 2.5% → 3.1%），标题 32px → 40px、封面主标题 52px → 65px；
  模板内 17 处硬编码字号（最小 0.68rem = 10.9px）与 `.section-num` 水印一并收编进该体系，
  外框固定留白同步收紧（垂直方向约 146px → 100px，占画布高 20% → 14%）。
  `SlideRenderer` 按每页内容量给出系数：内容偏少的页面（封面、结尾页）自动放大到 `1.425` 让版面更饱满，
  内容密集的页面保持基准，并由 FeatureGrid / Spotlight 在模板内按字段数与文本量自动降档以防溢出。

- **构建方式统一为 Tauri CLI**：`@tauri-apps/cli` 已作为开发依赖，请使用 `bunx tauri build`
  （不要再直接 `cargo build --release` / `cargo tauri build`）。

### Removed

- **信息图幻灯片（`Infographic` / `@antv/infographic`）**：移除 `@antv/infographic` 依赖与 `Infographic` 模板（模板数 18 → 17），`SplitLayers` 恢复为内置的分层卡片渲染（去掉右侧 @antv 语法可视化）。前端产物 JS 由 1820.92 kB 降至 978.61 kB。
- 旧牌组兼容：`SlideBlueprint.kind` 反序列化改为容错（未知 kind 回退为 `Cover`），已存在于数据库或 `.keynn` 中的 `infographic` 页面不会导致整个项目加载失败。

- **旧批量生成流水线死代码**：并发生成架构（25db08c）上线后遗留的整段旧流水线已删除，包括
  `run_page_plan` / `run_layout_plan` / `generate_content_slides_with_progress` /
  `repair_until_valid` / `normalize_blueprints` 及 `generator/audit.rs` 布局审计模块、
  `PagePlanResponse` / `LayoutPlanResponse`、布局规划缓存与修复函数；`PageStage` 移除从未构造的
  `Pending` / `Error` 变体（前端保留自有兜底状态）。同时删除无调用方的
  `GenerationConfig::multimodal_client`、`CryptoService::validate_password`、
  `db::update_project_media_root`。`cargo check` 警告 28 → 0。

## [0.1.0] - 2024-07-26

### Added

- **18 种幻灯片模板**：Cover、Closing、Overview、SectionIntro、FeatureGrid、Spotlight、SplitLayers、SectionList、FocusExample、OutcomeGrid、CenterGrid、Timeline、StepFlow、Process、Compare、IssueStack、Swot、Infographic
- **三步生成流程**：素材准备 → AI 生成 → 编辑完善
- **多比例幻灯片支持**：16:9、32:9、48:9，播放时自动拉伸至全屏
- **并发生成**：多页并行处理，实时跟踪每页状态
- **LM Studio 本地推理**：完全离线可用，支持自定义模型
- **加密导出/导入**：AES-256-GCM + Argon2id 加密的 `.keynn` 文件格式
- **首次运行向导**：引导用户配置 LM Studio 连接和模型选择
- **幻灯片编辑器**：网格视图 + 单页 JSON 编辑，支持单页修复
- **蓝图驱动的渲染架构**：PagePlan → SlideBlueprint → Vue 组件层层递进
- **AI 布局规划**：LLM 根据内容信号自动选择最佳模板
- **AI 图标匹配**：Embedding 模型语义匹配图标库
- **规范化与校验**：3 轮修复循环确保输出质量

### Technical

- **前端**：Vue 3 + Vite + TypeScript + Pinia + Vue Router
- **后端**：Rust + Tauri v2 + SQLite
- **LLM 集成**：OpenAI 兼容 API（LM Studio 本地推理）
- **加密**：aes-gcm、argon2、rand、base64
