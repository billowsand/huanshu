# 代码结构：纯 Rust 工程

**幻述是纯 Rust 项目**：没有 Node.js / bun，没有 WebView2，没有 Vue。三个 crate，一个可执行程序。

| Crate | 作用 |
|---|---|
| `crates/huanshu-core` | 业务内核：数据库、生成流水线、导入导出、设置（**不依赖任何界面框架**，`cargo tree -p huanshu-core \| grep -i tauri` 必须为空） |
| `crates/slide-typst` | 进程内嵌的 Typst 编译器：屏幕位图、公式位图、PDF 全走它 |
| `apps/huanshu-native` | 界面（GPUI Kit），唯一的可执行程序，只做转发 |

Tauri + Vue 版已于 2026-10 删除（`src-tauri/`、`src/`、`package.json`、vite/uno/tsconfig 配置一并删掉）。
迁移期的逐页功能对照表留在 `docs/native/parity.md`，截图在 `docs/native/reference/`（旧版）与
`docs/native/shell/`（原生版）。

- `huanshu_core::AppState`（`state.rs`）：设置、当前牌组、SQLite 连接与存储根；界面层用自己的锁包住它
  （原生版 `Mutex<AppState>`），服务函数只认 `&Mutex<AppState>`。
- `services/`：`generation`（流水线、重试、图标）、`projects`、`storage`（`.keynn` 导入导出与加密）、`media`、
  `settings`、`export`（PDF 与缩略图，包装 `slide-typst`）。错误类型是 `String`，界面直接透传。
- 事件：core 只认 `events::EventSink` / `CoreEvent`，`CoreEvent::wire()` 给出 `(事件名, 载荷)`；
  原生版经 `tasks::listen_events` 消费。线上格式由 `crates/huanshu-core/tests/fixtures/generation-events.json`
  锁定（`crates/huanshu-core/tests/generation_events.rs` 比对）。
- 带 `async` 的服务函数要求调用方处于 tokio 运行时中（`tasks::run_async`）；同步重活（PDF、缩略图、字体枚举）
  走 `tasks::run_bg`。界面层只做「取参数 → 调 core → 转错误」，**不要**把 SQL、文件读写或业务分支写回界面。
- 界面的「规则」也在 core：编辑器版式表 `editor_schema.rs`、图表校验 `chart_check.rs`、
  第二步进度规则 `generation_progress.rs`、第三步编辑规则 `slide_edit.rs`——每份都有快照单测
  （`crates/huanshu-core/tests/*.rs` 对 `tests/fixtures/*.json`）。快照是 Tauri 版还在时生成的，
  界面层（原生版）已按它们渲染，改 Rust 侧规则时快照与界面要一起改。

## 隔离数据目录（真机验证必读）

**真机验证一律在隔离目录里做，绝不写用户的真实数据**（2026-10 曾有一轮验证把用户真实项目的封面改坏并保存）。
设置 `HUANSHU_HOME` 后，数据库、`settings.json`、素材与 `bootstrap.json` 全部落在它下面（`state.rs::storage_paths`）；
未设置时与从前逐字相同。

```powershell
$env:HUANSHU_HOME = 'E:\huanshu\target\sandbox-home'
cargo run -p huanshu-core --example seed_demo -- $env:HUANSHU_HOME   # 已有库时加 --force 重建
```

`seed_demo` 建 9 个演示项目（全部版式 16:9 / 32:9 / 48:9、图表、图表边界、压力、图片，以及第二步用的
「生成记录演示」——一次以 error 结束、第 3 页失败的运行——和 60 个内容页的「长牌组」），并标记首次向导已完成；
拒绝以真实数据目录或 bootstrap 所在目录为目标。没有 LM Studio 时，生成与重试的成功路径只能人工验收。

不打开窗口也能生成与交付（同样只写 `HUANSHU_HOME`）：

```powershell
# 文稿 → 牌组（需要 <home>/data/settings.json 里配置好的模型服务）
cargo run -p huanshu-core --example generate_deck -- target\gen-home 讲稿.md "讲稿 32:9" ratio_32x9 dark-yellow
# 项目导出成未加密的 .keynn（可直接在应用里导入）
cargo run -p huanshu-core --example export_project -- target\gen-home 17 target\lecture.keynn
# 手写牌组 JSON → 图片进素材库 → 落库 → 导出 PDF/.keynn → 再把包导回来校验
cargo run -p huanshu-core --example build_deck -- target\build-home deck.json assets.json target\build-out light-editorial ratio_32x9
```

`build_deck` 走「契约校验 → 落库 → 导出 → 再导入」的完整服务路径：`assets.json` 把 `figure/…`
引用映射到文件，导入素材库后牌组里的引用改写成 `media:<id>`；导出后立刻用 `storage::import_project`
把包导回来，确认页数、比例与图片都在（丢图直接报错）。输出目录必须在仓库 `target/` 下。

`generate_deck` 走的是界面同一条 `projects` / `generation` 服务路径，事件压成逐页进度打印；
`--open <id> --export-pdf` 仍由原生程序导出带用户字体的 PDF。

## 原生界面（`apps/huanshu-native`，GPUI Kit）

逐页对照 Tauri + Vue 版，**目标是完整替代原版**：关键功能一项都不能丢，但**要贴合 GPUI、用好它的能力，不是把网页逐像素复制过来**。
功能性差距（缺信息、丢状态、数据安全、流程走不通）必须补；尺寸差几像素、悬停底色、控件形态、CSS 技巧（sticky、毛玻璃、两段式对话框）
这类表现层差异优先用 GPUI Kit 组件的原生做法，不算缺陷，不要为了像原版去模拟。
框架与写页面的规矩见 `apps/huanshu-native/README.md`；功能清单与进度是 `docs/native/parity.md`（做完一项改一项）；
原版截图 `docs/native/reference/`，原生截图 `docs/native/shell/`（`tools/shots.ps1`，同一份沙箱数据、同一主题）。
三个 crate 都是 workspace 成员，裸 `cargo build` / `cargo test --workspace` 会编 GPUI（GPUI Kit 编译慢，调试时可用 `-p huanshu-core` 绕开）。

- 外壳 `shell.rs`（标题栏 + 当前页 + 演示覆盖层），页面经 `ShellHandle` 换页、换主题、开演示；路由 `router.rs` 对应原版五条路由。
- 配色只用 `cx.studio().colors`：`theme/tokens.rs` 是从运行中的旧应用读出的 `--studio-*` 计算值（改 CSS 时同步）。
  `theme::apply` 同时写 GPUI Kit 的 `Theme.colors` 并重派生 `Theme.tokens`（组件读 tokens，不重派生主按钮就是白底）。
- 第一步的 Markdown 编辑器读 GPUI Kit 的 `Theme.highlight_theme`（底色、当前行、行号栏、语法高亮），
  每个主题一份在 `theme/editor.rs`，**不设就是白底蓝标题**；字体 / 行高在 `cx.studio().editor`。
  便签主题另有 `cx.studio().paper`（锤子便签式稿纸：32px 横线、页边、宋体、木纹 `notes/wood.svg`、纸张阴影），
  页面按 `paper.is_some()` 分支，不按主题 id 判断。
- 标题栏是自绘的（`widgets::title_bar`，不用 GPUI Kit 的 `TitleBar`：它的窗口按钮固定用 `Theme.foreground`，
  便签主题的深棕标题栏上看不见）。打开文稿时正中是文稿名（点它改名）；标题栏整条是拖动区（`HTCAPTION`），
  里面要接收点击的元素必须 `.occlude()`。工作流各栏顶栏同高 `workflow::HEADER_H`（64px）。
- 图标用原版同一套 Carbon（`icons::carbon("i-carbon:xxx")`，SVG 由 `slide_typst::render_icon_svg` 现生成）。
- 数据只经 `huanshu_core::services`；同步重活 `tasks::run_bg`，core 的 async 服务 `tasks::run_async`（进程内一个 tokio 运行时），
  生成事件 `tasks::listen_events`（`CoreEvent` 通道，替代 Tauri 的 `listen('gen:*')`）。
- 幻灯片位图只用 `slides::SlideImages`（包 `huanshu_core::preview::PreviewCache`），页面离开调 `release`。
  **每张不再显示的 `RenderImage` 都要 `drop_image`**，GPUI 不会回收图集。
- `PreviewCache::set_deck` / `set_wanted` 只在内容真变了时才重新打开失败闸：界面每帧都会调用它们，无条件打开会让编译不过的牌组每帧重试。
- 页面快捷键用 `track_focus` + `on_key_down`；**不要用 `observe_keystrokes`**（全应用的，会收到其他窗口和其他页面的按键）。
- 界面里的延时（防抖、自动跳页）用 GPUI 的 `background_executor().timer(..)`，**不要用 `tokio::time::sleep`**：它需要
  `tokio().enter()`，守卫跨 `.await` 留在 UI 线程上，两个计时同时在等就会乱序释放，tokio 直接 panic。tokio 只给 core 的 async 服务用（`tasks::run_async`）。
- 生成状态是应用级的 `generation::GenerationStore`（原版 pinia 的 `generation` store）：`Shell` 创建、经
  `ShellHandle::generation()` 下发，事件通道常驻在它身上，页面来去不影响在途生成。页面只读它
  （`state_for` / `snapshot_for`：store 正持有本项目用实时状态，否则用库里的静态状态）。全应用同一时刻
  只有一次生成或重试（`busy()`）。`ProjectModel.deck` 是 store 牌组的镜像：**第三步做编辑时必须把改动
  写回 store**（原版直接改 `gen.blueprints`），否则 store 下一次通知（如单页重试完成）会用旧牌组盖掉编辑。
  现在第三步的一切牌组改动只走 `WorkflowPage::commit_deck`（模型 → `GenerationStore::set_deck` → 落库）。
- **core 的生成与「当前打开的项目」已解耦**（2026-10，native-step3b）：一次生成属于它开始时的项目
  （`generation_runs.project_id`）——组装落库写那个项目的行并记一条 `assembling/assembled` 日志，
  `AppState.blueprints` 只在那个项目仍打开时镜像；单页重试的底稿与写回、
  `get_retry_layouts`、`get_generation_deck(project_id)`（运行到达过组装才返回牌组）都按运行所属项目，
  不看 `active_project_id`。原生版 `WorkflowPage::editing_locked` 也因此只在本项目生成/重试时只读；
  Tauri 侧 store 生成结束取牌组走 `get_generation_deck`（发起生成的项目；`/new` 未落库时保留
  `get_blueprints`）；用户已打开别的项目时（`activeProjectId` 变了）结果不写进 store，`loadFromJson` 会
  `stopListening`，生成结束后界面不再自己存牌组（core 已落库，再存会把别的项目的牌组写进来）。
- 演示是盖在当前页上的覆盖层（与原版一致），打开即全屏，全屏时外壳不画标题栏。Esc 照原版：先关全览；
  全屏时只退出全屏，非全屏时才退出演示。
- `apps/huanshu-native/build.rs` 把 Windows 主线程栈调到 8 MiB：默认 1 MiB，debug 构建打开第三步表单就栈溢出（release 不会）。
- **平台差异集中在 `platform.rs`**（标题栏的除外，在 `widgets::title_bar`），页面里不要再写 `cfg!(target_os)`：
  - 退出与菜单：`platform::init` 设 `QuitMode::LastWindowClosed`（关掉最后一个窗口即退出；Windows/Linux 本来如此，
    macOS 默认会留在 Dock）；macOS 另加菜单栏与 ⌘Q / ⌘H / ⌥⌘H / ⌘M（GPUI Kit 不替应用做，不加则 ⌘Q 无效）。
    ⌘Q 不经过窗口关闭流程，与 Windows 上点关闭一样**不**弹设置页的「未保存」确认。
  - 快捷键：「Ctrl/⌘ + 键」一律 `platform::primary_modifier`（即 `Modifiers::secondary()`），显示文字用
    `platform::shortcut_label("s")`（`Ctrl + S` / `⌘S`），不要写死 `modifiers.control` 或 "Ctrl"。
  - 文件对话框一律 `platform::pick_paths` / `save_path`（回调式），**两个平台都是异步的**：面板开着时界面线程照常跑
    GPUI，回调经 `update_in` 回来。
    - Windows/Linux 用 rfd 的 `AsyncFileDialog`（面板跑在自己的线程上，保留类型过滤与父窗口）。
      **不要换回同步的 `rfd::FileDialog::pick_*` / `save_file()`**：它在 GPUI 的点击回调里直接跑一层 Win32 模态
      消息循环，期间主窗口的重绘 / 定时器消息照常派发进来，GPUI 一处理就要借用正被外层 `App::update_entity`
      借着的 App，`RefCell already borrowed` 直接中止进程（2026-10 实测：第一步点「上传文件」打开面板几秒内必崩，
      与文稿有没有文字无关）。macOS 的同步 `runModal` 有同样的 AppKit 模态循环问题，所以那边不用 rfd。
    - macOS 走 GPUI 的 `prompt_for_paths` / `prompt_for_new_path`（异步、没有类型过滤：选完按扩展名筛，保存时缺扩展名自动补）。
    - 因为都是异步的，「拿到路径之后」的逻辑放在回调里，并在回调里**再查一次**进行中标志（面板开着时可能又点了一次）。
  - 默认字体按平台：`slide_typst::DEFAULT_FONT` / `DEFAULT_MATH_FONT` / `DEFAULT_CODE_FONTS`（Windows 与 Linux：
    微软雅黑 / Cambria Math / Cascadia Mono、Consolas；macOS：苹方 / STIX Two Math / Menlo、Monaco），
    core 的 `FontSettings::default`、界面字体、设置页常用名单都从这里取；macOS 另在 Typst 兜底链末尾加
    冬青黑体 / 黑体-简 / 宋体-简（苹方是按需下载的系统资源）。Windows 上的取值与之前逐字相同。
  - 系统字体枚举（`huanshu_core::fonts`）：Windows 走 DirectWrite，其余平台走 fontdb（与 typst-kit 扫字体同一个库）。
  - 「字体装了没有」一律 `platform::font_installed(name, &cx.text_system().all_font_names())`，**不要**只在
    `all_font_names` 里比字符串：设置存的是英文名（`SimSun`），GPUI 在 Windows 上按系统语言列名（中文系统是 `宋体`），
    只比清单会把宋体、微软雅黑都判成没装、整个界面悄悄落到 Segoe UI（2026-10 实测）。Windows 另走
    `huanshu_core::fonts::has_family`（DirectWrite `FindFamilyName`，认全部本地化名，几微秒）。
  - Windows 上文字用灰度抗锯齿（`platform::init` 的 `set_text_rendering_mode(Grayscale)`）：GPUI 默认跟随系统 ClearType，
    中文笔画细而毛、深色底带彩边；原版 WebView2 也是灰度。笔画仍比 Chromium 略细，那是 GPUI 的 DirectWrite 光栅化
    （推荐渲染模式的网格对齐 + 着色器的 gamma），要再改只能 patch `gpui-pre-windows`。
- macOS 构建：只需 Xcode Command Line Tools（GPUI Kit 开了 `runtime_shaders`，不用完整 Xcode 的 Metal 编译器），
  数据目录是 `~/Library/Application Support/auto-slidev-studio/`（数据与 `bootstrap.json`
  同在这一个目录）。`.app` 从访达打开时不继承 `HUANSHU_HOME`，沙箱验证直接跑 `target/release/huanshu-native`。
- 主题存在 `app_settings` 的 `app_theme` 键，与 Tauri 版（WebView localStorage）暂不同步。
- 量内存要量**本进程**：PowerShell 里的 `$PID` 是 PowerShell 自己。只读查看器阶段实测（release，5 分钟每 100ms 翻一页）工作集稳定在 385–412 MiB。
  原生版的向导取 core 的目录，没有原版「向导指向真实目录」的问题。

## 独立播放器（`huanshu-player`）

演示被扩展成了一个独立应用：只读 PDF 与 `.keynn`，不碰数据库、不生成、不编辑。
**主题只换播放器外壳**（舞台底纹、控制条、胶片条），PDF 的幻灯片内容不跟着变——它是烘焙好的画面；
`.keynn` 是源数据，换主题会重新渲染幻灯片。

- **crate 结构**：`apps/huanshu-native` 现在是 **lib + 两个 bin**（`src/lib.rs` 里 `pub fn run()`，
  `src/main.rs` 与 `src/bin/player.rs` 各一行）。播放器复用 app 的主题 token、控件、Carbon 图标、
  `platform`（异步文件对话框、全屏、退出语义）与 `password_dialog`；自己的代码全在 `src/player/`
  （`mod.rs` 根视图+首页、`source.rs` 页面来源、`keynn.rs` 工程包、`presentation.rs` 播放视图、
  `fonts.rs` 字体设置、`settings.rs` 设置）。打包：`scripts/package-native.ps1 -Player` 出便携 exe 与
  `HuanshuPlayer_<版本>_x64-setup.exe`（独立产品键 `HuanshuPlayer`、装到 `%LOCALAPPDATA%\HuanshuPlayer`，
  与编辑器的 `HuanshuNative` 并存，互不覆盖）。`build.rs` 用 `compile_for("huanshu-player")`
  单独写版本资源（ProductName / FileDescription 都是「幻述播放器」），**不要**改回 `compile()`，
  否则两个 exe 会共用编辑器的元数据。
- **PDF 引擎是 hayro 0.9**（Apache-2.0/MIT，纯 Rust）。注意 `typst-render 0.15.1` 已经依赖 hayro **0.7.1**，
  它没有图像缩放的 SIMD 路径，同一份 32:9 图文牌组要 **1000–1500 ms/页**；0.9 只要 **40–60 ms/页**
  （4K 171 ms，25 页缩略图 162 ms）。所以播放器**显式依赖 0.9**，两版并存只是多编一次。
  改版本时只改 `player/source.rs` 的适配层。实测见 `docs/tasks/pdf-player.md`。
- **拉伸在光栅化里做，不是缩位图**：PDF 用 `render_into` 传 `Affine`（x/y 各自缩放），
  按目标像素网格出图，字仍是 1:1。
  `.keynn` 走 Typst，只能等比出图，拉伸退回「按宽度出图 + 舞台贴满」，与编辑器里的演示一致。
  三种铺法：等比（黑边）/ 拉伸 / 补边（主题底纹透出来，这是与等比的唯一区别）。
- **一条后台渲染线程**（文档在 hayro 里不是 `Send`，且解析缓存只能单线程用）：界面层发
  `(页, 出图像素)`，收回 RGBA。**换代机制**：舞台尺寸或铺法一变就 `Source::begin_generation()`，
  后台把旧代号的请求直接丢掉——否则切铺法后队列里会排一串按旧尺寸渲染的大图，当前页要等好几秒
  （实测踩过：5 张 7680×2160 排在前面，页面卡在「渲染中…」）。
- **预取规则**：当前页没出图时**只请求当前页**；出图后才预取 −1…+3。单页光栅上限约 8.3 MP（4K），
  超出按比例降。淘汰的图必须 `drop_image`，不能直接 `drop`（GPUI 不回收图集）。
- **`.keynn`**：zip（`manifest.json` + `content/project.json` + `content/blueprints.json`
  + `content/media.json` + `content/media/images/<filename>`），加密包外面是一层 AES-256-GCM
  （`CryptoService`）。素材按 `media:<id>` 用 `Assets::insert_bytes` 注入，牌组经
  `slide_v2::migrate_deck` 后交给 `export::renderer().render_pixels`。加密包先弹 `password_dialog`，
  密码错了把错误写回框里。
- **设置**存 `<data_dir>/player.json`（主题、铺法、字体、最近打开），**不调 `AppState::load()`**
  （不建库、不写用户数据）。字体设置页从首页或播放控制条打开（`--fonts` 可直接启动到该页），
  也可在播放中调；改字体立即保存并让 `.keynn` 重渲（PDF 是成品画面，不受影响）。
  旧 `player.json` 没有 `fonts` 时从 `bootstrap.json` 迁一次，之后只认播放器自己的设置。
- **翻页箭头只在指针贴边时出现**（现场反馈：常显会压住幻灯片内容）：舞台左右边缘各有一个
  96×120 的透明命中区，`on_hover` 才把箭头画出来，点击这个命中区就是上一页/下一页，
  其余位置点击仍是「下一页」。箭头本身**不注册命中盒、不 `occlude`**——否则指针停在箭头上
  会让命中区退出悬停，箭头闪烁。编辑器里的演示（`present.rs`）是同一套改法，两边别只改一处。
- 已知差距：播放器的播放视图与编辑器里 `present.rs` 还是两份实现（编辑器有全览缩略图、主题重渲），
  合并成一份需要把 `present.rs` 接到 `player::source` 上；已在此记录，别让它们长期分叉。

# Auto-Slidev 模板扩展说明

## 新增一个 Slide 模板的标准流程
当你要给 Auto-Slidev 增加一个新模板时，按下面顺序改（幻灯片只由 Typst 渲染，见「Typst 原生 PDF 导出」一节；
Rust 生成侧只产出 blueprint，前端没有幻灯片组件）：

1. `crates/slide-typst/typst/layouts/`
   新建 `<kind>.typ` 版式，并按「新增一个版式」登记（`main.typ`、`lib.rs` 的 `TEMPLATES` / `SUPPORTED_KINDS`、fixture）。
2. `crates/huanshu-core/src/types.rs`
   新增 `SlideKind` 枚举项，以及该模板对应的数据结构。
   若它是**预设版式**（`layout_map::PRESET_LAYOUTS` 的一员），同时在
   `crates/huanshu-core/src/layout_map.rs` 登记 `PRESET_LAYOUTS` 与 `preset_elements`：
   该页从 `elements[]` 读哪些元素、各在哪个 slot、来自哪个扁平字段、是否必选。`migrate`、`problems`
   与 `frames/preset.typ` 都以这张表为准，漏登记会让预设页的元素被静默丢掉。
3. `crates/huanshu-core/src/generator/layout_rules.rs`
   在 `LAYOUT_RULES` 表里加一行（布局提示词由这张表生成，代码过滤也用它）：
   - `use_when`：什么时候应该选这个模板、它和相邻模板的边界是什么
   - `requirement` + `check`：什么时候**不能**选（硬条件，宜宽松，多个信号取 OR）
   - `blocked_aspects`：哪些比例下版式会崩（如超宽下的双栏/单图）
   另在 `crates/huanshu-core/src/generator/layout_scoring.rs` 的 `PRIORS` 加一行先验分，并在 `SCORE_RULES`
   写上哪些页面信号该给它加分（LLM 失败时的兜底排序靠这张表）。
4. `crates/huanshu-core/src/generator/utils.rs`
   在 `blueprint_schema_hint()` 里加入严格 JSON 示例。
5. `crates/huanshu-core/src/generator/slides.rs`
   在内容生成提示词里加入该模板的字段要求。
6. `crates/huanshu-core/src/generator/normalize.rs`
   增加默认值修复、长度收敛、tone/icon 修复。
7. `crates/huanshu-core/src/validate.rs`
   增加结构校验，避免生成结果进入非法状态。
8. `crates/huanshu-core/src/editor_schema.rs`
   编辑器的版式表（中文名、图标、说明、字段、默认内容）与表单定义（`list_sections` / `object_sections` 的字段、
   「新增一项」模板 `new_item`）。改完同步更新快照 `crates/huanshu-core/tests/fixtures/editor-schema.json`
   （单测逐字比对，并检查每个 kind 都有条目、字段名真实存在、默认值能反序列化）。前端经 `get_editor_schema` 读取，
   **不要在界面层另写字段表**。
9. 文档
   更新 `CLAUDE.md`，把版式用途、字段和新增流程记录下来。


## 做新模板时最容易漏掉的点

- 只写了 Typst 版式，没有把它接到 `SlideKind`
- 预设版式没有在 `layout_map.rs` 登记它读哪些元素（校验放行、渲染却静默丢掉）
- 只改了 layout 选择，没有补内容生成提示词
- schema hint 不完整，导致 LLM 输出字段漂移
- 没有 normalize/validate，偶发坏 JSON 会直接进渲染阶段
- 没有写"不要使用此模板"的规则，导致模板被误选
- 在 schema hint 里写 `"section": "NN"` 示例值：LLM 会照抄（历史上 process 页全是 09、section_intro 全是 01）。
  章节号（幻灯片上的大号 `.section-num`）由代码决定：`derive_page_plans` 按 H2 序号写入
  `PagePlan.section_number`（与提纲总览共用 `planning::chapter_number`），流水线末尾和兜底页用
  `normalize::stamp_section_number` 覆盖 LLM 输出；按反馈修复单页时保留原章节号


## 移除一个 Slide 模板（反流程）

2026-09 实例：移除 `Infographic` 模板与 `@antv/infographic` 依赖，模板数 18 → 17。
**不要重新加回 @antv/infographic**（用户明确弃用；`SplitLayers` 右侧也一并改回内置分层卡片渲染）。

反流程比加模板多两个易漏点：**LLM 提示词白名单**和**旧数据兼容**。

Typst 与前端：
1. `crates/slide-typst/typst/layouts/<kind>.typ` 删文件，去掉 `main.typ` 的 `layouts` 表、`lib.rs` 的 `TEMPLATES` /
   `SUPPORTED_KINDS` 中的项，以及 fixture 里该 kind 的页（2026-09 那次删的还是 Vue 模板；Vue 模板已于 2026-10 全部移除）
2. `crates/huanshu-core/src/types.rs`：`SlideKind` 变体与 `SlideBlueprint` 中该模板专属字段（与第 1 步同处）
3. `crates/huanshu-core/src/editor_schema.rs`：该 kind 的条目与表单定义，并更新快照 `tests/fixtures/editor-schema.json`
4. （编辑器字段表已全部在 Rust，前端无需再改）

Rust（变体与 `SlideBlueprint` 字段必须同时删干净，否则各处 struct 字面量编译不过）：
6. `crates/huanshu-core/src/types.rs`：`SlideKind` 变体 + `SlideBlueprint` 字段
7. `crates/huanshu-core/src/generator/layout_rules.rs`：`LAYOUT_RULES` 中该模板的行（提示词白名单与规则文案由它生成）；`crates/huanshu-core/src/generator/layout_scoring.rs`：`PRIORS` 与 `SCORE_RULES` 中该模板的行；`crates/huanshu-core/src/generator/planning.rs`：各 `SlideBlueprint { .. }` 字面量；若是预设版式，还要删 `layout_map.rs` 的 `PRESET_LAYOUTS` 与 `preset_elements` 条目（单测固定了 22 个预设）
8. `crates/huanshu-core/src/generator/slides.rs`：内容生成提示词的字段要求
9. `crates/huanshu-core/src/generator/utils.rs`：`slide_kind_name`（`SlideKind → snake_case`）映射、`blueprint_schema_hint`
10. `crates/huanshu-core/src/generator/normalize.rs`：默认值修复分支 + 字面量
11. `crates/huanshu-core/src/validate.rs`：结构校验
12. 文档：README 模板数、CHANGELOG（新增 `[Unreleased]`，不要改已发布版本号条目）

必查两点：
- `grep -rn "<模板名>" crates apps` 应 0 命中（仅剩迁移说明/测试里的字符串）
- **旧数据兼容**：`SlideKind` 是 `#[serde(rename_all = "snake_case")]` 外部标签枚举，删变体后 DB / `.keynn` 里带旧 kind 的牌组会**整体反序列化失败**，而 `services/projects.rs` 用的是 `unwrap_or_default()` → 项目静默变空。所以 `SlideBlueprint.kind` 挂了
  `#[serde(deserialize_with = "de_slide_kind")]`（未知 kind → `Cover`），并有回归测试 `legacy_infographic_kind_degrades_without_losing_slides`。
  Typst 侧对没有版式的 kind 渲染「Typst 版式尚未实现」占位页，不会丢页。


## 布局选择：候选 + 全局分配

生成流水线（`crates/huanshu-core/src/services/generation.rs` 的 `run_pipeline`）分三段，布局**不再逐页即时决定**：

1. **2a 并发规划**（`slides.rs::plan_single_page`）：每页 enrich + `planning::layout_candidates_for_page`，
   LLM 只按「本页适配度」给 2-3 个候选打分，**提示词里不要再加多样性信息**。
   提示词只列出本页**可用**的 kind（并说明其余 kind 为何不可用），候选再经 `sanitize_candidates`
   按同一张适用条件表过滤（见下）；`section_summary` 页不调 LLM，直接 `section_intro`；
   LLM 失败时用 `fallback_candidates`（两个不同的可用 kind）。
   LLM 回复由 `generator/candidate_parsing.rs` **逐条宽松解析**（不要改回直接反序列化
   `Vec<LayoutCandidate>`：一条坏条目会让整份回复作废）：容忍 kind 拼写漂移（`FeatureGrid` /
   `feature-grid` / `KeynoteFeatureGridSlide`）、分数格式（`"8"`、`8.6`、`"7/10"`、百分制、小数）、
   外层结构漂移（顶层数组、`layouts` 键、单个对象、多包一层）；缺分数按排名给 8、7、6…。
   解析只管语法，能否使用仍由 `sanitize_candidates` 判定；丢弃的条目写进 `02-layout-NN.parsed.json` 的 `dropped`。
2. **2b 全局分配**（`planning::assign_layouts`，纯 CPU、确定性）：最大化
   `Σ score − 3·相邻同款 − 1·隔页同款 − 2·超出上限的次数`，单一 kind 上限为内容页数的 30%（至少 2）。
   先 Viterbi 精确求解相邻项，再做单页交换的局部搜索处理全局项。结果只取决于候选，与并发数无关；
   分配明细写入调试目录 `02-layout-assignment.json`。权重常量在 `planning.rs` 的 `ADJACENT_SAME_PENALTY` 等。
3. **2c 并发生成**（`slides.rs::generate_single_page_pipeline`）：content → normalize → validate/repair。
   repair 最后一轮仍可能用 `pick_different_kind` 换模板，此时不会回头重排其他页（少见，可接受）。

### 图表页（`chart_focus`）

数据来自 Markdown 的 ```` ```chart ```` 围栏块（`input.rs` 解析，`ChartSpec::problems()` 不通过就直接报错给用户），
按位置挂到 H2/H3，由 `planning::push_text_unit` 分页：
- 正文短（`content_units` ≤ `CHART_PAGE_SPLIT_UNITS` = 150，约 300 汉字）：首图随文本页（chart_focus：左侧 2-4 条解读 + 右侧图表）；
- 正文长：**拆成两页**——文本页不带图、照常选版式，图表紧跟着单独成页（带截断 200 字的原文做解读语境）；
- 同一文本单元的其余图表各追加一页；H2 走 `section_summary` 时它自己的图全部单独成页。
- **带图表的页固定 `chart_focus`**（`planning::forced_kind`，与 section_summary → section_intro 同一机制）：
  它是唯一渲染图表的模板，换成别的模板等于静默丢掉用户数据。所以 repair 最后一轮、`make_fallback_slide` 也都回到 chart_focus。
- **chart 由代码挂载，不让 LLM 抄**：内容提示词只让模型写 `points`；`normalize::ensure_chart_from_page_plan` 在**校验之前**
  和每轮 repair 之后用 page plan 的原值覆盖。数据错误 LLM 修不了，绝不能让它进 repair 循环（否则最后一轮换模板丢图）。
  反馈修复（`repair_slide`）同样保留原 chart。enrich 不会把 `visual_need=chart` 降回 `text_only`。
- **图表由 Typst 原生绘制**（`crates/slide-typst/typst/lib/chart.typ`）：缩略图、演示、编辑器预览、PDF 全走它，不需要 WebView。
  它移植自已删除的 ECharts 版 `buildChartOption`，几何按旧 ECharts SSR 输出逐项对过（栅格边距、平滑曲线的
  控制点与防过冲钳制、pin 气泡路径、环形图 48%/66% 半径与圆角、图例），五种图与旧 SVG 的平均像素差 ≤ 0.43。
  它现在是图表的唯一实现（前端已不依赖 ECharts）。与原 option 一样，只有 `fs(n)` 的字号乘本页字号系数（`ctx.scale`），
  边距、线宽、符号尺寸是固定 CSS px。
  - 数值轴：ECharts 的 `nice` 取整（`{1,2,3,5}×10ᵏ`，目标 5 段，含 0）；数字千分位、最多两位小数、无浮点尾巴（`format-number`）。
  - 类目太多时隔 k 个显示一个标签（不旋转、不缩小）；相邻数据标签会相撞时整组不画（高亮 pin 照画）。
  - 环形图：扇区之间切出约 2px 缝隙露出卡片（ECharts 用页面底色描边，主题里没有不透明的页面色）；0 和负值扇区不画；
    标签按左右两侧推开、引线避开圆环，扇区很多又挤在一侧时仍可能重叠（ECharts 同样会）。
  - 堆叠面积的负值按 0 处理；负值柱从 0 向下画，圆角在远端，标签在柱下。
  - 画不出来的数据（类型未知、缺列、非数字、环形图没有正数、chart 不是对象）由 `chart-read` 判定，卡片里显示占位和原因，
    **绝不能编译失败**：一张坏图会让整份导出和整副缩略图一起失败（有单测）。图表里的字符串一律当纯文本（有注入单测）。
- 内容量估算（typst `content-load`）跳过 `chart` 键：数据行不是排版文字，计入会让图表页一律落到最小字号。
- 图表数据校验只有一份：`crates/huanshu-core/src/chart_check.rs`（`ChartProblem` 枚举，`chart_problems_json` 接受任意 JSON）。
  `ChartSpec::problems()` 用 `message_en()`（解析 Markdown、`validate.rs`，措辞被测试与 LLM 报错依赖）；Step3 编辑器
  「图表数据（JSON）」框与高级 JSON 经 `chart_problems` 命令取 `message_zh()`。编辑框的校验是异步的：输入后 150ms 防抖，
  只有最新一次输入、且仍在发起校验的那一页时结果才生效；只有通过校验的 JSON 才写回牌组；失焦时立即校验还在等待的输入
  （否则粘贴后马上点别处会丢掉修改）。
- 配色两份：屏幕 CSS（`--chart-*`，`themeFromCssVars` 读取）与每个 typst 主题字典的 `chart`（`palette` 6 色、`grid`、`axis`、
  `success`，`_check.typ` 校验键集合与色数），文字色用主题的 `ink` / `muted`。改主题的图表色两边一起改。
- 卡片校准结果（删除 Vue 模板前在对照页实测）：绘图框宽度一致（646/647），高度差 ≤ 5px（仅「有副标题、无页脚」时，源自通用 `content-page` 几何）；
  左栏要点与 focus_example 同一套度量（card-title 标题、caption 正文 70%、序号同标题字号）；卡片底色取 `paper`；
  图表标题为墨色（模板里的 `text="var(--primary)"` 在屏幕上不生效，13 处模板都如此，typst 一律按屏幕实测）。
- 回归与目检：`crates/slide-typst/tests/fixtures/charts.json`（五种图）与 `charts-edge.json`（负值、千分位、小数、30 个类目、
  单点、全零、含 0/负值扇区、12 扇区、6 系列、四种占位）。改了 `chart.typ` 后渲染出图目检：

  ```bash
  cargo run --release -p slide-typst --example render_fixture -- crates/slide-typst/tests/fixtures/charts.json target/chart-check --png --theme dark-blue
  cargo run --release -p slide-typst --example render_fixture -- crates/slide-typst/tests/fixtures/charts-edge.json target/chart-check/edge --png
  ```
- 来源角标 `chartSourceLabel()` 与 `chart-focus.typ` 的 `source-caption` 必须同步；`source` 是内部枚举，不能原样显示。

### 表格页（`table_focus`）

数据来自 Markdown 的 GFM 管道表格（`input.rs` 解析）：表头行 + `|---|:--:|` 分隔行，对齐由冒号决定
（`:--` 左、`:-:` 中、`--:` 右，空为左）；`\|` 转义竖线留在同一格。表格按位置挂到 H2/H3，
**H2 之前（封面/引言）的表格忽略**，与图片同一规则。表格行不进正文段落。

- 与图表页同一套「代码挂载、模型只写解读」的机制：表格页固定 `table_focus`（`planning::forced_kind`），
  换模板会静默丢掉用户数据；`normalize::ensure_table_from_page_plan` 在校验前和每轮 repair 后用 page plan 的
  原值覆盖 `SlideBlueprint.table`，内容提示词只让模型写 2-4 条 `points`。
- 一个文本单元最多带一个数据对象：正文短时首图/首表随文本页（图表优先），其余图表/表格各自成页
  （`planning::push_text_unit` 的 `inline_chart` / `inline_table`）。
- `TableSpec::problems()`（`types.rs`）校验列数、行数与每行单元格数、对齐数组长度；解析阶段直接报错给用户，
  `validate.rs` 对编辑后的牌组再查一次。模型修不了表格数据，**绝不能让坏表进 repair 循环**。
- `elements/table.typ`：卡片式表头/数据行/来源角标，`fit-height` 缩放；16:9 不放大小字号（放大后
  六字表头会折成孤字），宽屏可长到 `wide-fit-max`；行数上限 12，超出在角标注明「共 N 行，仅显示前 12 行」。
  表格数据画不出来时显示占位和原因，**绝不能编译失败**（一张坏表会连累整份导出与缩略图）。
- `layouts/table-focus.typ`：左侧解读要点（`list.bullets`）+ 右侧表格卡，16:9 表格占 7/12，宽屏占 2/3；
  `layout_map::TABLE_FOCUS` 登记 `side=list` + `main=table`。
- 表格页不能转换成图文页（`media_placement` 的拒绝名单与图表页一致），只能「在下一页新建」。

### 引文页（`quote_focus`）

数据来自 Markdown 引用块（`input.rs` 收集连续的 `>` 行）。**不是所有 `>` 块都是引文**，旧版把 `>`
当提示框（callout）留在正文，这条行为不能丢。判定规则：

- 最后一行是署名（以 `——` / `—` / `–` / `--` 开头），或正文被一对匹配的引号包住（`“”`、`「」`、`『』`、`‘’`、`""`）；
- 命中才产出 `QuoteSpec { text, attribution }` 挂到所在 H2/H3（外层引号被剥掉）；不命中就把原始 `>` 行原样放回正文段落。
- 与图片同一位置规则：引用块必须位于某个 H2/H3 内（文档标题之后），否则解析直接报错给用户。

与图表/表格同一套「代码挂载、模型只写解读」的机制：

- 带引文的页固定 `quote_focus`（`planning::forced_kind`），换模板会静默丢掉用户数据；
  `normalize::ensure_quote_from_page_plan` 在校验前和每轮 repair 后用 page plan 的原值覆盖
  `SlideBlueprint.quote` 并强制 kind，内容提示词只让模型写 2-4 条解读 `points`（不得改写、替换或转述引文）。
- 引文在原 `PagePlan` 只有一条，挂到 H2/H3 的文本单元：正文短时随文本页，正文长时单独成页
  （`planning::push_text_unit`，与图表/表格的优先级是 图表 > 表格 > 引文；带作者图片的页不内联引文，
  因为 `media` 页画不了引文）。
- `normalize::make_fallback_slide` 只在 kind 为 `QuoteFocus` 时带 `quote`；`slides.rs::repair_slide` 保留原引文。
- `elements/quote.typ`：大号引号图标 + 标题字号引文 + 短强调线 + 署名（`meta` 字号、`muted`）；
  卡片填满整个 slot 高度，宽屏可增长到 `wide-fit-max`，16:9 保持原几何；缺 `quote` 或正文为空显示占位，
  **绝不能编译失败**。
- `layouts/quote-focus.typ`：左侧解读要点（`list.bullets`，16:9 占 5/12，宽屏 1/3）+ 右侧引文卡；
  没有要点时引文占满整页。`layout_map::QUOTE_FOCUS` 登记 `side=list` + `main=quote`。
- `QuoteSpec::problems()`（`types.rs`）只要求正文非空；`validate.rs` 对编辑后的牌组再查一次。
  编辑器在 core 的 `quote_focus` 表单里可改 `quote.text` / `quote.attribution`。
- 引文页也不能转换成图文页（`media_placement` 的拒绝名单），只能「在下一页新建」。

### 适用条件表（`generator/layout_rules.rs`）

`LAYOUT_RULES` 是「模板何时可用」的唯一来源，以下全部从它派生，**不要再在别处手写模板白名单或硬约束**：
- 布局提示词（`prompt_rules`：可用 kind 白名单 + `use_when` 文案 + 不可用 kind 的原因 + 超宽比例的软偏好）
- LLM 候选过滤（`sanitize_candidates`，丢弃时 `eprintln` 原因）
- 所有确定性兜底：`fallback_candidates`、repair 最后一轮的 `pick_different_kind`、`make_fallback_slide`
  都走 `planning::eligible_fallback_kinds`，只会返回可用 kind

现有硬条件：`step_flow` 要点 ≤4 / `process` 要点 ≥5；`compare` 需 pair 或 comparison；
`issue_stack` 需 warning/causal 或问题类措辞；`swot` 需 matrix 或 SWOT 措辞；`spotlight` 需
`preferred_assets` 非空；32:9 禁 `spotlight`，48:9 禁 `spotlight`/`compare`/`focus_example`；
`section_intro` 仅且必须用于 `section_summary` 页；`chart_focus` 仅且必须用于带 ```` ```chart ```` 的页；Cover/Overview/Closing 不在表中，永不可选。

不变量：`UNIVERSAL_CONTENT_KINDS`（`feature_grid`、`section_list`）对任何内容页、任何比例都可用，
兜底链依赖它保证总能找到可用 kind——给这两个模板加硬条件前先改兜底逻辑（有单测守护）。

### 数字看板（`stat_board`）与每页落点（`takeaway`）

一页如果论点落在几个数字上（1783 条评论、6 倍、540 起、64.4%），卡片网格会把数字埋进句子，
所以有专门的数字版式：

- 数据是 `SlideBlueprint.stats: Vec<StatItem>`（`value` / `unit` / `label` / `note` / `tone` / `icon`），
  `value` **必须是数字**（位数、百分比、金额、倍数）；`normalize` 会丢掉不含数字的项，
  否则附录页会把「STO-TR-HFM-E」当成大号数字。
- 版式 `layouts/stat-board.typ`：每块是「左大数字 + 右说明/出处」的 KPI 面板，块按可用高度拉伸
  （16:9 两列×两行、32:9 两列、48:9 三列），所以稀疏页也不会在页面上半截留一片空。
  数字字号由块高推出来（`calc.min(height * 0.42, cover-title * 1.35)`），再用 `fit-height` 收进数字栏。
- **怎么被选中**：`planning::assign_layouts` 末尾的 `is_figure_page` 会把「至少 3 条要点含数字、
  数字要点占多数、没有图/图表、LLM 选的是卡片网格（feature_grid / outcome_grid / split_layers）」
  的页改成 `stat_board`，理由里记 `[figures: …]`。这条是确定性兜底：模型倾向于按「四个环节」的结构
  选卡片，读不出「这页讲的是数字」。`LAYOUT_RULES` 里它没有硬条件（图多图少都能用），只在提示词里描述。
- `takeaway` 是**每页一句落点**，渲染成页面底部的结论带（左侧 primary 细线 + 半透明底）：
  `enrich` 为每页写一条（≤30 字），`normalize::ensure_takeaway_from_page_plan` 投影到蓝图，
  `content-page` 在正文下方 `place` 出来，并把它和页脚合成一条底部带。
  - 新字段**必须同时写进该 kind 的 `editor_schema` `fields`**：`SlideBlueprint` 的 `Serialize` 会经
    `slide_contract::project` 按编辑器字段表投影，漏了就会被序列化静默丢掉（DB、导出、预览都看不到）。
  - 底部带用 `place` 放在一个定高块里。早前它跟着正文流走，正文高出几像素就把页脚挤到第二页
    （一张幻灯片变两页）。版式自己算 `avail` 时要减掉 `bottom-h`，`content-page` 负责这部分。

### 兜底打分表（`generator/layout_scoring.rs`）

LLM 没给出可用候选、repair 最后一轮换模板、生成兜底页时，用这张表给所有内容模板打分排序，
再经上面的适用条件表过滤。它取代了旧的 `safe_fallback_kind` if 链（旧链规则顺序会让
「summary + 2-4 要点 → outcome_grid」抢先截走 timeline/workflow/问题类页面）。

- `PRIORS`：每个内容模板一行先验分（平局时偏向通用模板），单测要求恰好覆盖 15 个内容模板
- `SCORE_RULES`：每行「信号命中 → 给某模板加权重」，带 `signal` 标签；兜底候选的 `reason`
  会列出命中的前 3 个信号，可在 `02-layout-assignment.json` 里看到
- 权重约定：具体结构信号（content_shape、warning、问题措辞）3-4，辅助信号 1.5-2，
  泛化提示（要点数、密度）0.5-1。调权重后跑 `layout_scoring` 的单测，它们固定了典型页面的首选
- `PROBLEM_WORDS` 由 `layout_rules` 导出，两张表共用

页面初始信号来自 `planning.rs::infer_signals`：关键词用多字词组（`ARCHITECTURE_PHRASES` 等），
**不要**再用单字「层」或泛词「时间」；density 用 `content_units`（拉丁词数 + 汉字数/2），
因为中文没有空格，按空白分词会让几乎所有中文页都判成 low。

### 观测与真机探针

每次生成在调试目录（当前应用数据目录下的 `.slidev-gen-debug/`，与 `settings.json` 同级）写出；
单页重试也使用当前数据目录，不沿用旧记录中的启动目录路径。程序启动目录只用于资源查找，
不能作为写入目录（macOS 从访达启动时可能位于只读文件系统）。写出内容：
- `02-layout-NN.parsed.json`：该页解析出的候选与 `dropped`（解析不了的条目及原因）
- `02-layout-assignment.json`：`stats.assigned` 与 `stats.llm_top_choice`（逐页取 LLM 首选时的
  牌组）的对比——相邻/隔页重复次数、kind 分布、最大占比（`section_intro` 不计）；
  `traded_down_pages`（为多样性改选）、`fallback_pages`（走了确定性兜底）、逐页候选
- `05-layout-final.json`：repair/兜底之后**实际渲染**的分布，及与分配结果不一致的页
- 生成日志「布局分配」一行汇总上述关键数字

调权重、改规则或换模型后，用真机探针在固定文档上对比（需 LM Studio 在跑，读应用的 settings.json）：

```bash
cargo test -p huanshu-core --lib layout_probe -- --ignored --nocapture
```

默认文档 `crates/huanshu-core/fixtures/layout-probe-sample.md`（覆盖对比/架构/流程/时间线/SWOT/风险等页型）；
环境变量 `LAYOUT_PROBE_MD` / `LAYOUT_PROBE_ASPECT`（`16x9`/`32x9`/`48x9`）/ `LAYOUT_PROBE_OUT` /
`LAYOUT_PROBE_SETTINGS` 可覆盖。只跑 enrich → 候选 → 分配，18 页约 90 秒（qwen3.5-9b，并发 4）。
LLM 回复即使不是合法 JSON（实测出现过单引号字符串），`candidate_parsing` 也会按模式抢救出 kind/score。


## 素材库图片与按页插入

素材有两个来源，统一由 `crates/huanshu-core/src/assets.rs` 的 `AssetCatalog` 表达：

- 项目目录下的 `figure/`、`public/` 文件：`collect_assets` 会为每个文件产出 `figure/x.png`、`/figure/x.png`、`x.png` 三种拼写；
- 素材库图片：文件在 `<media_dir>/projects/<id>/images/`，元数据在 `media_assets` 表，引用形式是 `media:<id>`。

`AssetCatalog.refs` 是**蓝图里合法可用的引用集合**（校验用），现在没有提示词目录。`AssetCatalog` 只做
「合法引用集合」：**收全部素材库图片**（旧版只收前 24 张，第 25 张起会被判缺图，已修）。

要点：

- 生成期**不选图片**（模型不做视觉配对，`preferred_assets` 恒空，`spotlight` 不会因素材自动入选；
  enrich / 内容生成 / 反馈修复的提示词都不列素材目录），但**文稿里作者自己写的图片引用会被用上**。
  `![说明](media:12)` / `![说明](figure/x.png)` 由 `input.rs` 解析进 `PagePlan.images`（单行图片 + 紧随的斜体图注；
  文档标题之后、任何 H2 之前的图忽略，图片行不进正文）；有图页在规划阶段**强制 `media` 版式**
  （与 `chart_focus` 同理：换模板会静默丢图），`normalize::ensure_media_from_page_plan` 在校验前和每轮 repair 后
  挂 `media_items`。像素尺寸由生成服务从 `media_assets` 补进 `PagePlan.images`。
  - 构图算法在 `media_placement::choose_layout`：按每种构图（right/left/top/bottom）里图片的**实际显示面积**
    （`object-contain`、位图不放大）取最大；没有文字 → `gallery`；左右并列时按页序交替，避免整副牌组每页图都在同一侧。
  - 图片栏宽度在 `media.typ` 的 `media-column-share` 里按「所有图并排的自然宽度 / 正文宽度」算（夹 16%–72%），
    竖截图不会再塞进固定 8/12 的图片区留下大片空底；文字区超过 48% 宽且至少 2 条要点时排成两栏。
  - 16:9 走同一套规则，夹的范围让结果与原来的固定 5/12 接近；32:9 / 48:9 则是「窄图片栏 + 宽文字栏」。
- 用户在第三步插入图片：`media_placement::attach_media` 把图片写成页面上的 `media_items`（引用 + 图注），
  再用新 `media` 版式渲染。页码就是牌组顺序（封面 = 第 1 页），素材挂在 slide 上，插页/删页后跟着原页走。
- `media_placement` 是插入/删除/移动/转换/拆页的唯一规则来源，界面只调它，不自己拼路径：
  - `Append`：追加到已有 `media` 页；`spotlight` 页追加到旧 `images` 图集。
  - `Convert`：普通文字页转成 `media`，保留标题类字段，把卡片/面板等收成最多 4 条要点，`dropped` 列出丢弃的结构；
    `cover` / `overview` / `closing` / `chart_focus` 不允许转换。
  - `NewPageAfter`：在目标页后插一张 `media` 页，原页不动。
  - 单页最多 6 张；同页按引用去重；>6 张应拆页。
- `media` 版式（`crates/slide-typst/typst/layouts/media.typ`）：`media_layout` 取
  `auto | right | left | top | bottom | gallery | feature`；图片区按张数构图（1 张 hero、2 张双列、
  3 张左一右二、4 张 2×2、5–6 张 3×2），每格 `contain` + 图注。
  `auto`：无要点 → `gallery`；1–4 张 → `right`；5 张以上 → `feature`。
- 超宽比例（32:9 / 48:9）图片区一律**一行等高铺开**（`media-grid` 的 `wide` 分支）：页面很矮，
  「主图 + 缩略条」会把主图压成细条、3×2 也让每格太小。
- `media` **不在 `LAYOUT_RULES`**：它只由编辑器插入，生成器永远不选它。`SlideKind::ALL` 有它，
  所以 `editor_schema`、`blueprints` 序列化、`slide-typst` 的 `TEMPLATES` / `SUPPORTED_KINDS` 都必须登记。
- 「转换本页」是有损的：只保留标题类字段与最多 4 条要点，其余结构写进 `MediaAttachReport.dropped`；
  选择框里必须先写明会丢什么。封面 / 目录 / 结尾 / 图表页不能转换（只能「在下一页新建」）；
  旧 `spotlight` 页可以转（`image` / `images` 迁进 `media_items`）。
- 图片目前一律 `object-contain`（保比例、留白），`SlideBlueprint` 没有裁剪/画框字段；每张图的 `fit`（contain / cover）
  是 P2。导入素材时 `services/media.rs` 用 `image_size::image_dimensions` 读文件头写 `media_assets.width/height`；
  `.keynn` 导出/导入携带宽高。
- 单页重试：目标页已有 `media_items` 时 `plan_page_retry` 直接拒绝（重试会丢图）；牌组页数变了也拒绝，
  提示整副重新生成或先还原页数。整副重新生成会替换牌组，手动素材丢失（P2 再研究保留），所以
  「开始 AI 生成 / 重新生成全部」在牌组有素材时先弹确认（`media_placement::media_count`），这条不能省。
- 旧 `spotlight` 的 `image` / `images` 原样保留、原样渲染；把 spotlight 转成 `media` 时，两者迁入 `media_items`。
- 素材库删除不会自动改牌组：导出/预览会显示缺图占位并报告，避免静默改用户内容。

## 元素层（Typst，P1 已落地）

版式不再直接画卡片、时间线、图表等，而是调用 `crates/slide-typst/typst/elements/` 里的元素渲染器：

- 元素签名 `render(ctx, el, width, height)`，过渡期部分元素多一个 `f`（页面 fit 因子，P2/P3 收口）；
  元素只画自己矩形内的内容，**不画页头、页脚、章节号、结论带**，也不发分页。
- `typst/lib/elements.typ` 是「类型 id → render」的注册表（`known` / `render`），`main.typ` 引入它以强制编译校验；
  新增元素要同时在注册表、`slide-typst/src/lib.rs` 的 `TEMPLATES` 登记，并补 `fixtures/`。
- `cards` 是唯一带 variant 的元素：`grid` / `outcome` / `stack` / `agenda` / `icon`，分文件在 `elements/cards-*.typ`。
- `typst/lib/media.typ` 是图片占位 / `contained` / `tile-grid` 的唯一实现（原先 chart、media、spotlight 各一份）。
- 版式自己的页面骨架、页头、页脚、结论带仍由布局画；`P3` 会把这些收进 `typst/frames/`，届时元素容器才由
  `layout + elements[]` 驱动。
- `typst/frames/`（P3 起）：`full` / `split` / `stack` / `grid` 四个内容骨架，`registry.typ` 是 layout → render 表；
  `main.typ` **先看 `slide.layout`**（v2）再看旧的 `slide.kind`。分栏比例按元素类型决定（chart/media 主区 7/12，
  stats/media/list 的上下带 0.28/0.4/0.35）。新增骨架要同时登记 `frames/registry.typ` 与 `slide-typst/src/lib.rs`
  的 `TEMPLATES`，并在 `tests/fixtures/v2-combos.json` 补一页。
- **22 个预设就是 22 个命名骨架**：`migrate` 写 `layout: <kind>`，`frames/preset.typ` 把元素还原成扁平字段后调用
  `layouts/registry.typ` 里的旧版式；导出/预览已统一走 v2（`prepare_export_values` 最后 `migrate_deck`）。
  每个预设读哪些元素、放在哪个 slot、来自哪个扁平字段，只由 `crates/huanshu-core/src/layout_map.rs` 的
  `PRESET_LAYOUTS` / `preset_elements` 决定；`slide_v2::problems` 用它拒绝预设读不到的元素与错 slot，
  `migrate` / `preset_fields` 也按它生成与还原。**不要**在 `slide_v2.rs` 或 Typst 里另写一份预设→元素表。
  像素回归在 `crates/huanshu-core/tests/slide_v2_render.rs`：迁移前后逐页 PNG 字节相等。
  `content-load` 跳过 `schema/layout/type/slot/variant`，`elements` 只按子项计数，保证迁移不改变字号。
- **存储已是 v2**（`crates/huanshu-core/src/slide_v2.rs`）：`db::update_project_blueprints` 统一把 v1 迁成
  `layout + elements[]` 再落库；读侧一律用 `slide_v2::parse_deck`（或 `deck_to_legacy`）投回扁平字段。
  `SlideBlueprint::Serialize` 仍是 v1 投影（编辑器、Typst、事件、`get_blueprints` 都还读它），P3 再切。
  新增/修改版式字段时两边都要过：v2 元素在 `slide_v2::migrate`，v1 扁平字段在 `editor_schema`。
  映射有逐页往返测试：`to_legacy(migrate(x)) == x`（`fixtures/all-layout-blueprints.json`）。
- **编辑器（P3 最小版）**：`slide_v2::editor_deck` 在加载时把预设 v2 页投回旧表单、通用 `layout + elements[]` 页
  原样保留；第三步检测到 `layout/elements` 就走 `render_v2_form`（骨架 chips、页面字段、元素 slot 选择、
  上移/下移/删除、15 种元素「+ 添加」、payload 在高级 JSON 里编辑）。侧栏「新建组合页」插入一页 `full + list`。
  保存/应用与服务端都用 `slide_v2::problems`；`update_project_blueprints` 同时接受 v1 与 v2。
  元素默认 payload（`slide_v2::default_element`）与「元素 → 旧列表表单」映射（`editor_schema::element_form_spec`）
  都在 core，界面不另写。切换骨架用 `slide_v2::layout_slots` 重排 slot（左右 = main/side 交替），
  新增元素走 `slot_for_new_element`；`grid` 每个元素各占一格（不设 slot 容量），预设页每种元素只允许一个。
  `GenerationStore` 的静态牌组也走 `editor_deck`（不是 `deck_to_legacy`），第二步与第三步、演示、PDF 才一致。

## 幻灯片字号体系（`type-sizes` / `--type-scale`）

幻灯片只由 Typst 渲染，字号体系在 `crates/slide-typst/typst/lib/base.typ`（它移植自已删除的 Vue 版 `--type-scale`）：

- 逐页系数 `slide-type-scale(slide)`（由 `content-load` 估算内容量）：内容极少的页（封面/结尾）`1.425`，
  中等 `1.325`，密集页 `1.25`；`main.typ` 把它放进 `ctx.scale`，`type-sizes(scale)` 得出 `ctx.ty` 的整套字号。
  版式里只用 `ctx.ty.*`（再乘 `fit-height` 的 `f`），**不要**写裸字号。
- `content-load` 跳过 `chart` 等非排版字段（见「图表页」）。
- 已知边界：`spotlight` 侧栏在「3 个面板 + 每面板多项」时放不下；`normalize` 已把面板条目收口到 4 项，
  侧栏用 `fit-height` 实测缩放，仍放不下时裁切并报告溢出。

## 幻灯片字体角色

用户在「设置 → 外观与字体」里独立选择 6 类字体：标题、副标题、正文、注释与标签、数字与序号、代码。
幻灯片里每一处文字都落到其中一类（界面字体 `--font-interface` 只服务 Studio 外壳）。

- Typst 侧：`services/export.rs` 的 `font_roles` 把设置写进 `ExportOptions.fonts`，`main.typ` 放进 `ctx.fonts`，版式里用
  `txt(ctx, "<role>", …)`（`components.typ`）。判断依据是「这段话在版式里扮演什么角色」，**不是字号大小**：
  例如 SWOT 的策略结论借用注释字号但属于正文，Process「关键动作 03」里的计数属于数字。
- 字重：全局 `set text(weight: "regular")`，要粗体标题须在设置里直接选粗体字族。
- CSS 侧（`src/themes/typography.css`）只剩 Step1 的 Markdown 预览 `.md-preview`：整体正文，标题与代码块单独接管；
  另有 `#app *` 把 Studio 外壳的字重拍平成常规体。

## 报刊·钴蓝主题（`light-editorial`）

取样自报刊/杂志版式，2026-10-16 按确认的设计预览升级：暖白纸面 `#f6f5f0`、黑墨 `#141414`、钴蓝 `#2549d8`；方角、细线与开放分栏。详细规范见 `docs/design/editorial-design.md`。
幻灯片样式在 `crates/slide-typst/typst/themes/light-editorial.typ`（`family: "editorial"`）；`src/themes/editorial.css`
现在只管 Studio 外壳与主题 token（Vue 模板删除后，它的幻灯片规则一并删除）。

- 顶部 3px 钴蓝线、内容页灰色细分隔线与灰色副标题；底部统一品牌、细线与真实页码。标题和数字加粗，封面采用左侧大标题、右侧描边编号（有长文测量收缩）。
- **双色大标题**：封面与结尾标题在第一个全角逗号/冒号/竖线或破折号之后断开（ASCII `:` / `|` 必须后跟空白，
  `10:30` 不会断），后半句换行并改用钴蓝。规则在 `lib/components.typ` 的 `title-tail` / `headline`（Typst 正则走
  Rust regex，不支持前瞻，所以写成 `[:|]\s`）；有单测 `editorial_headline_sets_the_tail_in_the_accent`。普通内容页标题不分色。
- 共用卡片与目录卡片改为上细线；成果页和图表页采用竖向列线。其余版式仍复用兼容的终端几何；不要全局移除 `is-terminal` 对 editorial 的兼容，否则会影响已有版式。
- 首页采用刊头标题、真实项目数、宽屏双列方角卡片与项目文字封面；Vue 与原生 token 同步。设置页「套用主题推荐字体」与自定义刊名/期号仍待后续需求。

## Typst 原生 PDF 导出（实验中，`crates/slide-typst`）

独立的 workspace crate，由 `crates/huanshu-core/src/services/export.rs` 接入应用，界面在 `apps/huanshu-native/src/export.rs` 显示进度与结果（见下方「应用接入」）。它在进程内嵌入 Typst 编译器，把 `SlideBlueprint`
JSON 直接排版成矢量 PDF，不依赖浏览器和 typst CLI。它也是**唯一的幻灯片渲染器**（屏幕上的缩略图、演示、编辑器预览都是它
光栅化的 PNG，见下方「Typst 缩略图」），Vue 模板已于 2026-10 删除。原先它是 Vue 模板之外的另一套
版式实现。22 个模板（`SUPPORTED_KINDS`）与全部 6 个主题（`SUPPORTED_THEMES`：便签·稿纸、终端·纸/墨、报刊·钴蓝、暗·琥珀/星图）都已移植；
未知主题 id 回落到便签（`main.typ` 的 `themes` 表兜底，`services/export.rs` 会把回落记进导出报告）。以后新增的模板在移植前
会渲染成「Typst 版式尚未实现」占位页，不会丢页，导出结果弹窗会列出这些页。

- Rust（`src/lib.rs`）：`Renderer::with_system_fonts()` 扫描一次系统字体（约 0.5 秒，进程内复用），
  然后调用 `render_pdf(&slides, &ExportOptions)`，返回 `Rendered { pdf, pages, overflows, missing_assets }`。
  自定义 `World` 只提供四类文件：`include_str!` 内嵌的模板、虚拟的 `/deck.json`、
  `/icons/<set>/<name>/<rrggbb[aa]>.svg`（由 `build.rs` 内嵌的 Carbon 图标集按颜色现生成，alpha 转为不透明度），
  以及 `/assets/<n>.<ext>`（校验过的图片，见下）。
- 图片（`src/assets.rs`）：调用方用 `ExportOptions.assets`（`Assets`）把蓝图里出现的每种引用写法
  （`media:<id>`、`figure/x.png`、`/figure/x.png`、`x.png`）映射到文件路径或字节，`data:` URI 会直接解码。
  编译前每张图都会按文件头识别格式，并用与 Typst 相同的解码器完整解码一遍：**一张坏图本来会让整份导出失败**。
  BMP 转成 PNG（Typst 不支持 BMP，素材库支持）；SVG 用 usvg 校验。引用缺失、远程 URL、坏文件都记进
  `missing_assets`（页号 + 原因），模板显示带引用名的占位图。Typst 只看到按序号命名的虚拟路径和像素尺寸，
  看不到引用字符串本身。只有会显示图片的模板（`assets.rs` 的 `IMAGE_KINDS`：`spotlight`、`media`）才解析图片：
  蓝图在切换 kind 时会保留 `image` 字段，若对所有页面都解析，会白白读盘解码，还会误报缺图。
- `spotlight` 与屏幕版的有意差异：`images` 在屏幕上是轮播，PDF 里改为平铺（最多 6 张，超出的显示 `+N`）；
  位图不会放大到超过原始像素尺寸（与 `object-contain max-w-full max-h-full` 一致），SVG 可以自由缩放；
  侧栏用 `fit-height` 实测缩放，取代按字数分档的 `sideScale`。
- 模板（`typst/`）：`main.typ` 负责分发；`lib/base.typ` 放单位、字号体系、富文本、图标和自动缩放；
  `lib/components.typ` 放标题、页面骨架、卡片和色调；`themes/<id>.typ` 是主题 token（取自对应的主题 CSS）；
  每个版式一个 `layouts/<kind>.typ`。
- 主题接口：每个 `themes/<id>.typ` 导出一个 `theme` 字典（paper/card/ink/muted/edge/primary 系、media-bg、stripe、
  sheet 系、lead 系等）加 `background(w, h)` 页面背景绘制函数。子字典固定为 `radius`（card/sheet/pill）、
  `tracking`（title/label）、`deco`（ruled/tape/double-frame/certificate/stamp/section-num 开关）和
  `tones`（neutral/blue/green/amber/red，各含 solid/text/bg/border/contrast，对应屏幕版 `toneVars()` 的
  `--*-bg/--*-border/--*-light/--*-contrast/--*`）。键集合由 `themes/_check.typ` 编译期校验
  （`Renderer::check_theme_interface`，有单测守护），新增键要所有主题一起加。
- 主题分支：版式里优先用 `deco` 开关和 token 表达差异；不够时再按主题的 `family` 分支（`"notes"` /
  `"terminal"` / `"glass"` / `"editorial"`，对应屏幕版 CSS：`notes-layouts.css`、`terminal.css`、无专属版式 CSS、
  `editorial.css`）。`"editorial"` 目前**同时让 `is-terminal(ctx)` 为真**（第一期借用终端几何），
  只在 `is-editorial(ctx)` 处另走分支：墨色标题线、实心钴蓝徽章、双色大标题。
  `is-terminal(ctx)`（终端 CSS 把所有元素拍平成面板）和 `is-glass(ctx)`（模板原始样式生效：玻璃卡、999px 胶囊、
  primary→透明的渐变分隔线——`divider-line()` 用渐变 rect 画，Typst 的 line 带不了渐变）都读 `family`，
  **不要按主题 id 判断**：新主题只要声明所属 family 就会走对分支，`_check.typ` 会校验它的取值。
- 约定：
  - 尺寸按 Vue 画布的 CSS px 书写，`px = 0.75pt`，16:9 页面正好是 13.333in × 7.5in。
  - 字号来自 `type-sizes(scale)`（移植了 `contentLoad` / `--type-scale`）。
  - 文本用 `line-box` 模拟 CSS 行高。
  - 模型输出的字符串一律经过 `rich()` 或作为纯文本渲染，**绝不拼成 Typst 标记**（有注入测试守护）。
  - 垂直居中用 `center-v`，**不要用 `align(horizon)`**：它会被继承进每个子网格单元格。
    同理，把一行卡片居中**不要写 `align(center, row)`**：对齐会继承进卡片里的每一段文字，标题、正文、
    条目全被居中（5 张卡片 3+2 的末行曾整张居中）。用 `pad(left: (width - row-width) / 2, row)` 把行推到中间。
  - 内容自适应用 `fit-height`：先测量，再二分搜索缩放系数（下限 0.4）。仍放不下时裁切，并发出
    `<slide-overflow>` 标记，Rust 侧在 `Rendered.overflows` 里报告。一页幻灯片必须恰好是一个 PDF 页面。
    裁切时内层块必须拿到实测的完整高度并设为 `breakable: false`，否则可分页的子块会被拆成片段叠在一起。
  - 布局参数**不要命名成 `h` / `v`**：会遮蔽 Typst 的 `h()` / `v()` 函数（报错 `expected function, found length`）。
  - 代码块里，**以 `+` 开头的续行会被当成新语句**（报错 `cannot join length with length`），多行算式要用括号包起来。
  - 屏幕版的 `flex justify-between` 两端文字**不要译成 `grid(columns: (1fr, auto))`**：`auto` 列先拿走右侧文字的
    完整自然宽度，右侧一长，左侧就被挤成一字一行（`split_layers` 层级条曾因此出错）。按 CSS `flex-shrink` 的
    做法实测两侧自然宽度、按比例收缩（见 `split-layers.typ` 的 `layer-row`）。`auto` 列只放图标、序号这类定宽内容。
  - 局部辅助函数**不要命名成 `center` / `left` / `top` 等对齐值**：会遮蔽内置的对齐常量，`align(center, …)`
    随即报错 `expected content, found function`。
  - 比例一律用 `aspect-of(ctx)`（由画布宽度推出），**不要读页面自己的 `aspect_ratio` 字段**：旧数据或手改过的
    页面可能没有这个字段，此时 32:9 页面会按 16:9 排版；`none in 字典` 还会直接编译失败。
  - 版式要超出内容区（如 `section_intro` 上下各外扩 4px）时，用 `place` 定位，不要放进文档流：
    哪怕在文档流里只多占 4px，也会被挤出一个新页面。
- 应用接入：
  - `huanshu_core::services::export::export_pdf(state, project_id, slides?, path, theme)`：传了 `slides`
    就导出它（编辑器传的是**已应用**的牌组，与预览、演示一致）；不传就读数据库里保存的蓝图。字体取
    「设置 → 外观与字体」的 6 个角色。`Renderer` 用 `OnceLock` 在进程内只建一次，首次导出要扫描系统字体
    （约 0.5 秒），渲染在界面侧经 `tasks::run_bg` 放后台线程。
  - 素材映射在 `export_assets`：项目文件来自 `assets::project_file_refs`，它和生成流程的校验集合
    `collect_assets` 共用同一份写法规则，素材库是 `media:<id>` → `<media_dir>/<storage_path>`。
    **不要另写一套引用规则**，否则生成时合法的图片可能在导出时找不到。
  - 返回 `PdfExportReport`：占位页（模板还没有 PDF 版式）、溢出裁切页、缺失图片，由界面弹窗展示
    （`apps/huanshu-native/src/export.rs::show_report`，进行中/成功/失败三框）。
    主题 id 不在 `SUPPORTED_THEMES` 时回落到便签，`theme_fallback` 字段记录请求的原 id。
    另有 `reveal_exported_file`，在文件管理器中选中导出的文件。
  - 界面入口：编辑器预览栏的「导出 PDF」按钮（`workflow/step3.rs`），以及首页导出对话框
    （`pages/home.rs`）里的「PDF 文档」选项；两边都走 `export.rs::begin_export` 的同一套三框。
  - 真机验证：命令行开关不窗口直接导出（`--open <id> --export-pdf <路径>`，退出码 0/1），
    或用 `apps/huanshu-native/tools/shots.ps1` 截图；保存对话框是系统原生窗口，需要人工点一下。
  - 完整 Typst 工程导出（原生版）：`Renderer::export_project(slides, options)`（`crates/slide-typst/src/lib.rs`）
    把牌组物化成独立工程的文件列表：`TEMPLATES` 里的全部模板（相对路径）、`deck.json`（数学公式已改写）、
    `assets/` 图片，以及本次编译**实际加载**的 `icons/<set>/<name>/<rrggbb[aa]>.svg`。图标是按颜色在编译期
    现生成的，不能从牌组静态枚举：`SlideWorld.recorded` 在 `file()` 里记录 `/icons/…` 与 `/assets/…` 请求，
    导出前用同一份 deck.json 编译一次（同时验证工程自包含、收集 `overflows`）。
    模板**只用相对路径**（`json("deck.json")`、`import "../vendor/…"`、`image("../icons/…")`、
    assets 用 `../assets/…`），在进程内 world 里仍解析成虚拟绝对路径；导出的工程因此不依赖 Typst 的
    `--root`/当前目录，避免 Windows 上 `typst compile main.typ` 把 `/vendor/…` 解析到 `C:\vendor\…`
    （用户实测过）。回归测试 `the_project_compiles_when_the_typst_root_is_not_the_project_directory`。
    - 字体**不过滤**：PDF 的 `compile()` 会丢掉本机没装的字族（避免 Typst 对每个回退项告警），工程导出保留
      完整配置链（`project_font_roles` + `standalone_math_fonts`），因为工程可能在装有这些字体的系统上编译；
      缺失字族只让 Typst 回落（有警告、不会失败），清单进 `TypstProject.unavailable_fonts`。
      `project_font_choices` 给出每个角色的首选字族与「本机未安装」列表，用于导出报告与 README。
    - `huanshu_core::services::export::export_typst_project(state, project_id, slides?, path, theme)` 写 zip：
      一个顶层目录（输出文件名的 stem）、`README.md`（编译命令、字体回退链与未安装字体、目录结构、图标重新
      导出说明）和一个空的 `fonts/` 目录；返回 `TypstProjectReport`（pages / files / fonts / missing_fonts /
      placeholder_slides / overflow_slides / missing_assets / theme_fallback）。zip 打包与 README 只在 core，
      界面不复制任何字体或素材规则。
    - 原生入口：首页导出对话框第四项「Typst 工程」（`pages/home.rs`，`platform::TYPST_PROJECT` 的 zip 过滤器），
      进行中/结果/失败框在 `apps/huanshu-native/src/export.rs`（`begin_typst_export` / `show_project_report`）；
      脚本开关 `--open <id> --export-typst <path>`（`cli.rs` / `main.rs`，配合 `HUANSHU_HOME` 沙箱验证）。
    - 测试：`crates/slide-typst/tests/project.rs` 用**真实目录**的 Typst World（`/x` → `<root>/x`）编译导出的
      文件列表，证明解包后不依赖应用即可编译；其中的 ignored 用例读 `TYPST_PROJECT_DIR`，可对真机导出的 zip
      做同样检查。core 的 `project_archive_contains_sources_readme_and_fonts` 检查 zip 结构、README 与未安装
      字体报告。
- 新增一个版式：写 `layouts/<kind>.typ`，在 `main.typ` 的 `layouts` 表登记，在 `lib.rs` 的 `TEMPLATES` 和
  `SUPPORTED_KINDS` 里各加一项，并确保 `fixtures/all-layout-blueprints.json` 里有该 kind 的页面（有单测检查）。
- 新增一个主题：写 `themes/<id>.typ`（theme 字典 + `background(w, h)`，键集合照抄现有主题，`family` 填它
  所属的 CSS 层），在 `main.typ`
  的 `themes` 表登记，在 `lib.rs` 的 `TEMPLATES` 和 `SUPPORTED_THEMES` 里各加一项，并在 `themes/_check.typ`
  里加 import（键集合校验会立刻发现缺漏）。token 值可以从同名主题的 CSS 变量抄（Studio 外壳也用它们），然后用
  `render_fixture --theme <id> --png` 逐 kind 目检（Vue 对照页已随模板删除，历史版本在 git 的 `experiments/typst/preview/`）。
- 验证：

```bash
cargo test -p slide-typst
cargo run -p slide-typst --example render_fixture -- --png
```

  第二条输出到 `target/slide-typst/`（PDF 加逐页 PNG）。还支持这些参数：`--kinds all`（包含占位页）、
  `--aspect ratio_32x9`、`--assets <manifest.json>`（图片清单，格式为 `{ "<引用>": "<相对清单的路径>" }`），
  以及指定输入：`crates/slide-typst/tests/fixtures/stress.json <out-dir>`（压力用例）、
  `crates/slide-typst/tests/fixtures/spotlight.json`（图片用例，配合 `--assets crates/slide-typst/tests/fixtures/assets.json`，
  覆盖 PNG/JPG/WebP/BMP/SVG、多图、缺图、坏图）。
- 移植时与旧 Vue 版（当时的屏幕版）有意不同的地方，现在屏幕上也是这样：Vue 的时间线在卡片较高时，节点会偏离时间轴（实测偶数列 y=407、奇数列 y=328，轴在 y=376），
  Typst 版按两侧最高的卡片计算上下区域，保证节点都在轴上；spotlight 的多图改为平铺；所有「按字数估算」的
  收缩规则都改成了实测；`center_grid` 的卡片区宽度上限（屏幕版固定 `max-w-2xl` 即 672px）在 32:9 / 48:9 下
  按 2 / 3 倍放宽，否则 8 列、12 列会被挤成细条；`outcome_grid` 卡片没有 `tag` 时不画空标签。
  按主题分：
  - 便签·稿纸：基本没有省略，装饰（稿线、纸胶带、双线框、证书框）全画。
  - 终端·纸/墨：玻璃阴影、inset 高光和 backdrop-filter 省略（终端卡片本来就是纯色面板）；动画一律取静止态。
  - 报刊·钴蓝：屏幕上卡片是「上方一条细线、无框」的报刊分栏，PDF 第一期走终端几何，卡片仍画细线全框
    （与纸同色、不显底）；Typst 侧不少 `else { 2 * px }` 硬编码圆角也保留着。其余（顶部 6px 钴蓝条、2px 墨色
    标题线、浅蓝副标题带、实心钴蓝徽章、双色封面/结尾标题）两边一致。
  - 暗·琥珀/星图：backdrop-filter 的模糊/饱和度丢弃，玻璃卡画半透明平铺填充（恰好等于 GlassCard 的内联样式）；
    `.slide-shell__ambient` 的动画模糊光斑按 preset 0 位置画静态径向渐斑（PDF 无模糊，且背景函数拿不到
    每页的预设选择）；`--shell-frame` 顶部约 1% 白的光泽低于可见阈值，省略；`.section-num` 水印在屏幕上被卡片的
    backdrop-blur 糊掉，PDF 里会透过半透明卡显出来；phase-chip/step-dot 的 86%→62% mix 渐变画成平的 tone.solid；
    tl-node 的 glow 阴影、phase-head::after / steps-wrap__glow 模糊光斑省略。closing 的 kicker/subtitle/note/mark
    照抄了模板里硬编码的 slate/琥珀色（屏幕在这些主题下同样不随主题变量变）。
- 数学公式（`$...$` / `$$...$$`）：PDF 由 `src/math.rs` 经 mitex 转成 `\u{1}I…\u{2}` 哨兵段、`rich()` 里 `eval`；
  原生界面的第一步预览由 `Renderer::render_formula` 出透明底 PNG 内嵌（`apps/huanshu-native/src/formulas.rs`
  的 TextView 插件，出图在后台、按「公式 + 行内/块级 + 颜色 + 字号」缓存，坏公式显示红色原文）。屏幕公式与
  幻灯片、PDF 是同一套 Typst 排版，**有意不用 KaTeX**（Vue 模板的 `markdown-it-katex` 已随模板删除）。
  三处定界规则必须一致：`math.rs`（PDF）、`generator/utils.rs`（生成的公式保护）、
  `huanshu_core::markdown_tools::{inline_math_content_ok, inline_math_close_ok, display_math_content_ok}`
  （预览插件据此后退不合法的 `$…$`，价格类文本不被吞；markdown-rs 的解析器自己做记号化，逐字对齐以 PDF 侧为准）。
  - Typst 的 `eval` 出错无法捕获，一个坏公式会让整份导出失败：`Renderer::failing_math` 先用 `math-check.typ`
    试编译全部公式（一次），失败时逐个定位，被拒的公式退回原文。mitex 能转换但 Typst 会拒的例子：`\frac{1}`、`\left(`、`\ref{x}`。
  - 输入字符串里的 `\u{1}`/`\u{2}` 会先被删掉，否则模型文本可以伪造哨兵段直接 `eval` 任意 Typst 代码（有单测）。
  - 内嵌的 mitex spec 在 `standard.typ` 的 `arrow-handle` 打了本地补丁（用 `math.stretch`）：上游依赖的 xarrow 用了
    Typst 0.15 已删除的 `style()`，且是 GPL-3.0，**不要重新 vendor xarrow**。
  - 预览公式按「正文字号 px × 0.75」排成 pt、出图 4 px/pt，显示尺寸 = 像素 ÷ 4 ÷ 0.75（`formulas.rs::logical_px`；
    只 ÷ 4 会把 pt 当 px，公式只有正文的 75%）；行内基线按图高 × 0.8 对齐（启发式）。
- 已知差异：没有阴影和毛玻璃（便签主题本身也基本不用）；`text-wrap: balance`（`base.typ` 的 `balanced`）
  目前只用在 `center_grid` 的居中标题上，其他页面标题仍按普通换行；屏幕版标题还会先分词再换行，PDF 没有；
  屏幕上一行放不下的超长标题会被裁掉（如 cover），PDF 版换行显示；未知图标在 PDF 里渲染为兜底图标
  （屏幕上 unocss 缺图标时不显示）。

### Typst 缩略图（迁移第一步）

迁移分五步完成：缩略图（Step2 看板、演示全览）→ 演示主画面 → Step3 编辑器预览与 Step2 详情 → 图表原生绘制 →
现在屏幕上每一处幻灯片都是 `slides::slide_frame` 里的一张 Typst PNG，没有别的渲染器兜底。

- 链路：界面 `slides::SlideImages` → `services::export::render_slide_thumbnails` →
  `Renderer::render_png`（**整副编译**，按 `only` 光栅化，返回 `data:image/png` 给 `<img>`）。
  命令复用 `services/export.rs` 的 `renderer()` / `prepare_export()`，主题、比例、字体、素材映射与 PDF 导出一致；
  图表由 Typst 直接绘制，不经过 WebView。启动时 `.setup` 在后台预热字体扫描。
- **页序**：`ctx.index` 决定溢出标记的页号。Step2 生成中有空位时只发已有蓝图组成的子集，Typst 的页序、返回的
  `index` 都是**子集位置**，组合函数再映射回传入数组的下标。
- 缓存键 = 蓝图 JSON + 子集位置 + 主题 id + 字体 + 宽度档位（64px）。响应按**键**落图，不按请求序号整批丢弃：
  后一次请求只含它那一刻变了的页，整批丢弃会让前一批的页永远等不到图（Step2 会一直显示加载底）。
- `enabled()` 为假只是不发请求、保留已有的图（全览关了再开不重渲）。
- **没有图时**：`SlideFrame` 显示加载框（`pending` 持续 300ms 后才淡入「渲染中…」，免得翻页就闪）。命令失败时
  `failed` 为真：有旧图就继续显示旧图、角上给「渲染失败 · 重试」，没有图就显示失败和重试；重试调 `refresh()`。
  **失败不自动重试**：`refresh` 每次都会立起 `dirty`，失败页的键又没落下，若照常接着请求会变成对 Rust 的死循环
  （编译不过的牌组每次都失败）。`placeholder` 页（没有 Typst 版式的 kind）照常显示 Typst 返回的占位图。
- 主题切换、字体变化时旧图一直显示到新图落下（键变了但 `thumbs` 不清），不会闪成加载框；只有 `resetKey` 变化会清空。
- Step2 的 `slideItems` 下标是**内容页序号**（牌组装配后前面有封面+目录、末尾有结尾页），缩略图直接用
  `slideItems` 的蓝图（含取自日志的蓝图），下标就是 `item.index`；不要再从 `props.blueprints` 切片加偏移。
- 性能：release 下 560px 宽每页约 5ms（光栅化）+ 整副增量编译约 20ms。根 `Cargo.toml` 的
  `[profile.dev.package."*"] opt-level = 2` 让依赖（Typst、光栅化）在 dev 构建里也优化：否则调试构建下一页要等
  几秒，而现在屏幕上的幻灯片全靠它（加了之后编辑器换页约 0.3 秒、`slide-typst` 渲染测试 24–45 秒 → 7 秒）。
- 位图宽度要按**显示的 CSS 宽度 × dpr** 给：Step2 卡片曾把实测的卡片宽再乘一次页面宽高比，16:9 下多渲 1.8 倍宽、
  48:9 下 5.3 倍，光栅化代价按像素数涨。
- **演示主画面**也走同一个组合函数的另一个实例：`wanted` = 当前页前 1 页到后 3 页、`maxCached: 10`、
  宽度 = 覆盖舞台所需的像素宽（拉伸模式取 `max(舞台宽, 舞台高 × 页宽/页高) × dpr`）。**当前页还没有图时 `wanted`
  只给当前页**：一次请求要等 `only` 里每一页都栅格化完才返回，带上 4 张全屏宽的邻页会让眼前这页多等几倍
  （dev 下进入演示从 6 秒降到 0.5 秒）；落图后再预取窗口。`wanted` 读 `stage.thumbs`，但组合函数初始化时就会调用它，
  所以经 `stageReady` 标志转一手（暂时性死区）。封面/结尾/SWOT 的入场动画、spotlight 轮播、图表动画都没有了。
- `wanted` 只决定请求哪几页，发给 Rust 的仍是整副牌（键里有子集位置，裁剪牌组会让翻页时全部失效）。
  `thumbs` / `lastUsed` 以数组下标为键，`shownKeys` / `pendingKeys` 以子集位置为键，淘汰时要换算。
- **comemo 缓存要回收**：`Renderer::compile` 每次编译后 `typst::comemo::evict(50)`。不回收的话 Typst 的
  记忆化缓存只增不减，应用开得越久内存越大。typst CLI 用 10，这里太紧：缩略图、主画面、PDF 导出交替编译
  不同的牌组，同一页两次编辑之间缓存就被清掉了。

### 自适应缩放（`fit-scale`）

`lib/base.typ` 的 `fit-scale(metric, limit)` 找最大可行的 `f`（区间 ≤ 0.005 停止），每次探测都要把整块内容重新排版：

1. 先测 `f = max`，可行直接返回；
2. 按幂律 `metric ∝ f²` 从不可行端往下猜（瞄准预测点略低处），直到找到一个可行点；
3. 之后在 (ln f, ln metric) 上做 **Illinois 修正的试位法**：同一端连续保留两次就把它的值减半，下一次探测
   会越过边界，而不是从一侧慢慢逼近（纯插值会这样，区间收不拢，探测次数和二分差不多）；
4. **只有**没找到更大的可行点时才测 `min`，它一个人决定返回 none。每次插值探测都夹在区间内侧 10%–90%。

`fit-height` 用它，`center: true` 直接用搜索时测过的高度居中。「单个数值 ≤ 上限」的调用点都用 `fit-scale`；
多条件的 `fits`（split-layers、section-intro 引导卡）和 metric 随 `f` 不单调的 overview 保留二分的 `fit-factor`。

- 与二分版对比：字号略大（更贴近可行边界），折行不变；fixture/stress 两副牌最大平均像素差约 4.6（整行子像素位移）。
- **性能结论**：`feature_grid` 持续追加正文时探测次数从 8–12（第二版插值）降到 5–7，但冷编译耗时与二分版
  打平（约 95–115ms，随机器负载漂移）。新内容的成本主要是首次排版与文字整形，不在搜索次数上；
  编辑器流畅靠的是前端的 `serial` + `progressive`，不是再抠搜索。
- 测量工具：`examples/bench_edit.rs`（`--only clip` 只跑持续追加正文的一段）、`examples/png_diff.rs`
  （`--align` 容忍整页平移）。**性能对比必须每次起新进程、`--rounds 1`**：同一进程里重复同样的内容会全部命中
  comemo 缓存（第三轮的「5 轮中位数」测出来的全是缓存命中，约 43ms）；新旧版本用改代码前复制出来的
  example 程序（模板是 `include_str!` 编进去的），交替多轮、取中位数。「替换一个等长字符」同样只测到缓存。
- 本机基准噪声很大（LM Studio 等负载下同一版本可漂移 2–3 倍），单次结果不能下结论。

### 编辑器实时预览与 Step2 详情（第三步）

- 编辑器只发**当前这一页**（`slides: () => [editorPreviewSlide]`，图在 `thumbs[0]`）：版式只依赖本页数据，单页编译最快。
- `PreviewOptions` 的 `serial`（同一时刻一个请求，期间变化合并成尾部请求）+ `progressive`（比画面新的过期图先落）
  让打字时预览每隔一次渲染更新一次、停手后落在最新内容；`resetKey: () => activeSlide` 换页时清空。
  换页作废在途响应靠 **generation 计数**（`resetAll` +1，响应带着发出时的值比较），不能靠键：
  换页后 `latestKeys` 要等下一次 `refresh` 才更新，旧页响应的键此刻仍然「相等」，会把上一页的图落到新页上。
- 没有图时一律显示 `slide_frame` 的加载框，不放裸的空白。
- 位图一律放在舞台层、铺满舞台，**不要**放进带 `transform: scale()` 的画布：Step2 详情曾把按舞台尺寸写的
  `<img>` 放进 `scale(舞台宽/1280)` 的画布，图被缩两次，只剩左上角四分之一。
- 内容缩到 `fit-min` 仍放不下时，`Thumbnail.overflow` 为真，编辑器在预览下方提示「超出部分被裁切」。

## 多比例幻灯片支持 (16:9 / 32:9 / 48:9)

### 32:9 / 48:9 的内容密度与宽屏组合（2026-11）

宽屏页保持 16:9 的页面高度、把宽度翻倍 / 三倍。原来「16:9 的版式直接拉宽」会让页面又空又稀：
三张卡片横在一行、正文两行、上下各留一大片空白。现在的做法分三层：

**1. 生成侧要多写内容**（`generator/slides.rs` 的 `canvas_rules(aspect)`，作为提示词里的
`Canvas:` 一条）：32:9 要求 4-6 张卡片 / 4-6 个要点 / 4-6 步 / 3-5 阶段等；48:9 再高一档。
宽屏还要**把结构字段填满**，否则页面就是一列段落加半页空白：卡片类（feature_grid / outcome_grid /
issue_stack）`body` 只留一句（≤50 字），另加 3-4 条 `items`（每条 ≤18 字）和一句 `conclusion`；
section_intro 预览卡两句（50-80 字）；split_layers 每层一句完整的话；media 要点两句。
所有字段都引用原文的事实、数字、人名与日期，**不许以省略号结尾、不许截断数字**。
`planning.rs` 的 enrich 也按比例放宽 `key_points`（16:9 1-6 / 32:9 3-8 / 48:9 4-10）。

封面与结尾由 `planning::assemble_slides` / `make_closing_slide` 组装，**不要往里写模型名或「由 … 生成」**：
那会让成品看着像验收样张。封面的标题带竖线（`讲稿（40 分钟）｜大模型…`）时，按竖线拆成「眉题进 badges +
后半段作 title」（`split_cover_title`），副标题取章节名（最多 5 个、` · ` 连接，`cover_subtitle`），
没有章节就留空；结尾只保留 `Q&A` 徽章。
数量上限必须同步放宽，否则模型写了也会被截掉：`normalize.rs` 与 `validate.rs` 都用
`AspectRatio::wide_factor()` / `card_limit()` / `sequence_limit()`（卡片类 ×1/2/3，
步骤/阶段/时间线每多一块 16:9 只 +2）。**改一处上限就要改另一处**（有单测
`wide_pages_keep_more_cards` / `wide_sequences_grow_by_two_slots` 与
`wide_canvases_ask_for_more_content_than_they_allow` 守住）。

**2. 版式侧把标题带铺满整行**（`lib/components.typ::content-page` 的 `lead: true`）：32:9 / 48:9 下
标题带横跨整页——章节号、标题在左，副标题当「断言」右对齐，下面一条细线；正文拿到**整页宽度**
和它之下的高度（`wide-header`）。早先把标题放进左侧 28%（48:9 为 22%）的一栏，标题栏下半截空着、
正文又少三成宽，一页只能排两列半；铺满整行后同样高度能排四列。长副标题在右侧折行，标题带自己
变高。`main.typ` 另给宽屏乘一个字号系数（32:9 ×1.12、48:9 ×1.2，`wide-type-boost`）。

**稀疏页还会「长大」**：`fit-page`（`lib/components.typ`）在宽屏把 `fit-height` 的上限抬到
`wide-fit-max = 1.5`——卡片、内边距、间距一起放大到填满高度，密页仍由 `fit-height` 缩回来；
16:9 的 `max` 保持 1，几何逐像素不变。

**3. 每个版式的宽屏构图**（`layouts/*.typ`，都只看 `aspect-of(ctx)`，不看页面字段）：

- `section_intro`：右侧不再是一行 3-4 张高卡片，而是整宽的「章节议程」行（`row-card`，
  6 张以上分两列），行高平分整页。
- `cover`：宽屏是海报式构图——标题块在左，右侧一条装订线 + 描边页码（`幻述 / PRESENTATION`），
  标题走 `balanced`（`text-wrap: balance` 的移植），长标题不会在第二行只剩两三个字；
  居中版放在 2 倍宽的画布上只剩中间一竖条。16:9 仍是居中版。
- `center_grid`：宽屏是标题带 + 整宽磁贴：≤4 张一行、5 张一行（「五根柱子」）、6 张 3+3、更多 4 列，
  末行不足时居中；16:9 仍是原来的居中一列。
- `feature_grid` / `outcome_grid`：≤4 张一行；更多时 32:9 三列、48:9 四列，末行居中。
- `media`：不再传 `lead: false`，标题带一样铺满整行；图片区超宽时仍是一行等高铺开
  （见「素材库图片与按页插入」）。
- `split_layers`：右侧层级条改成等高卡片（`right-content-spread`），按整页高度平分。
- `step_flow`：宽屏且 ≥4 步时改用竖向流程（节点列 + 整宽卡片），一行卡片会只剩中间一条。

**验收基准**：用户真实 32:9 牌组（`%LOCALAPPDATA%\auto-slidev-studio`）只读复制到
`target/real-copy-home`，用 `render_fixture --aspect ratio_32x9 --theme dark-yellow` 逐页目检；
`target/verify/deck-3.json` 是它的牌组快照。**绝不在真实数据目录里跑验证。**

### 功能说明
- 支持 16:9（标准）、32:9（超宽）、48:9（全景）三种幻灯片比例
- 生成时可选择比例，32:9 和 48:9 会自动调整布局（更多列、更宽的间距）
- **播放时拉伸到全屏**：无论什么比例的幻灯片，播放时都会拉伸填满屏幕
  - 32:9 幻灯片在 16:9 屏幕上播放时会横向压缩（看起来被压扁），这正是投到 32:9 大屏幕上的真实效果

### 相关文件

#### 后端 (Rust)
| 文件 | 改动 |
|------|------|
| `crates/huanshu-core/src/types.rs` | 新增 `AspectRatio` 枚举和辅助方法，`SlideBlueprint` 增加 `aspect_ratio` 字段 |
| `crates/huanshu-core/src/config.rs` | `GenerationConfig` 增加 `aspect_ratio` 字段 |
| `crates/huanshu-core/src/db.rs` | `Project` 增加 `aspect_ratio` 字段，projects 表增加 `aspect_ratio TEXT` 列 |
| `crates/huanshu-core/src/services/projects.rs` | `update_project_aspect_ratio` / `get_project_aspect_ratio` |
| `crates/huanshu-core/src/services/generation.rs` | `generate_slides` 接受 `aspect_ratio` 参数，传递给 Generator |
| `crates/huanshu-core/src/generator/planning.rs` | 布局规划提示词增加比例相关的布局规则（32:9 用 6-8 列，48:9 用 8-12 列等） |
| `crates/huanshu-core/src/generator/normalize.rs` | `apply_component_defaults` 根据比例调整 `cards.truncate` 等数量限制 |

#### 前端 (TypeScript/Vue)
| 文件 | 改动 |
|------|------|
| `crates/huanshu-core/src/types.rs` | `AspectRatio` 枚举与 `SlideBlueprint.aspect_ratio` |
| `crates/huanshu-core/src/db.rs` | `Project.aspect_ratio` + `projects` 表列 |
| `crates/huanshu-core/src/services/projects.rs` | `update_project_aspect_ratio` / `get_project_aspect_ratio` |
| `apps/huanshu-native/src/pages/workflow/step1.rs` | 比例选择器（16:9 / 32:9 / 48:9） |
| `apps/huanshu-native/src/present.rs` | 拉伸到全屏：Typst 位图按舞台尺寸非等比铺满 |
| `apps/huanshu-native/src/pages/workflow/step2.rs` | 卡片与详情按页面比例定框 |
| `apps/huanshu-native/src/pages/workflow/step3.rs` | 编辑器预览舞台按页面比例定尺寸 |
| `src/style.css` | `.pres-slide, .slidev-slide` 的 width/height 改为 CSS 变量 |

### 实现要点
1. **生成时**：`layout_rules.rs` 按比例屏蔽不适合的模板（`blocked_aspects`）并在布局提示词里加入软偏好
2. **normalize 时**：`apply_component_defaults` 根据比例调整各项数量限制（如 `cards.truncate(4 * cols_multiplier)`）
3. **播放时**：PresentationOverlay 计算 `stretchScale = { scaleX: vw/slideW, scaleY: vh/slideH }`，据此定出舞台尺寸，Typst 位图非等比铺满舞台（拉伸到全屏）


## 加密导出/导入功能 (.keynn)

### 功能说明
- 导出时可选择加密，勾选后需设置密码
- 导入时自动检测文件是否加密，如加密则提示输入密码
- 使用 AES-256-GCM + Argon2id 加密，密码强度需至少8字符且包含大小写字母和数字

### 加密文件格式
加密后的 .keynn 文件结构：
```
header.json (非加密，可读)
├── magic: "KNN2"
├── version: "2"
├── algorithm: "AES-256-GCM"
├── kdf: "Argon2id"
├── salt: "<base64 16字节>"
├── nonce: "<base64 12字节>"
└── test_ciphertext: "<加密的验证数据>"
payload.bin (加密的原始 ZIP 内容)
```

### 相关文件

#### 后端 (Rust)
| 文件 | 改动 |
|------|------|
| `crates/huanshu-core/Cargo.toml` | 新增 `aes-gcm`, `argon2`, `rand`, `base64` 依赖 |
| `crates/huanshu-core/src/crypto.rs` | 新增加密解密模块 `CryptoService` |
| `crates/huanshu-core/src/services/storage.rs` | `export_project(encrypted, password)`、`import_project(password)` |
| `crates/huanshu-core/src/crypto.rs` | `is_encrypted_file` |

#### 前端 (TypeScript/Vue)
| 文件 | 改动 |
|------|------|
| `apps/huanshu-native/src/password_dialog.rs` | 密码对话框（加密/解密两种模式、密码强度指示器） |
| `apps/huanshu-native/src/pages/home.rs` | 导出对话框的加密选项；导入时自动检测加密状态 |

### 实现要点
1. **加密时**：先创建标准 .keynn ZIP，然后用 Argon2id 从密码派生 32 字节密钥，再用 AES-256-GCM 加密
2. **验证机制**：header 中包含用同一密钥加密的测试字符串，解密时先验证测试字符串是否正确
3. **自动检测**：导入时调用 `is_encrypted_file` 判断是否需要密码
4. **密码强度**：必须包含大小写字母和数字，最少 8 字符

## 打包与发布（`apps/huanshu-native`，唯一的发布产物）

### 一键打包

```bash
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-native.ps1
```

`cargo build --release -p huanshu-native` → 产物汇总到 `dist-package/`：

| 产物 | 用途 |
|---|---|
| `huanshu-native_windows_x64.exe` | 免安装单文件，双击即跑 |
| `HuanshuNative_<version>_x64-setup.exe` | NSIS 安装包（currentUser 静默 `/S`，卸载 `uninstall.exe /S`） |

找不到 makensis（查 `Program Files (x86)\NSIS` 与 PATH）时只出免安装版并提示，不失败。

### 随 tag 发布

`.github/workflows/release.yml` 只保留 `native-windows` job（`windows-latest`，先 `choco install nsis`）：
依次跑 `scripts/package-native.ps1` 与 `scripts/package-native.ps1 -Player`，产物里**只上传两个安装包**：
`HuanshuNative_*_x64-setup.exe` 与 `HuanshuPlayer_*_x64-setup.exe`；不传免安装 exe，也不跑 macOS。
发布说明读 `.github/release-notes.md`——**说明文字放文件而不是内联，`.ps1` 里内联中文会被 ANSI
读成乱码**。CI 不需要 bun：构建是纯 Rust，Carbon 图标集已内嵌在 `assets/carbon/`。

### macOS 打包（`scripts/package-native-macos.sh`）

```bash
scripts/package-native-macos.sh               # 本机架构；--universal 合成 arm64+x86_64；--no-dmg 只出 .app 与 zip
```

`cargo build --release -p huanshu-native` → 组装 `dist-package/幻述.app`（`Info.plist` 由脚本生成，图标用
`assets/app-icon/icon.icns`，Bundle ID `com.auto-slidev.studio.native`）→ 签名 → `huanshu-native_macos_<arch>.zip`（ditto）
与 `HuanshuNative_<version>_macos_<arch>.dmg`（hdiutil，带「应用程序」快捷方式）。

- **签名**：默认 ad-hoc（`codesign -s -`；Apple 芯片不跑无签名的二进制，改过 Info.plist 必须整体重签）。
  ad-hoc 包在别的 Mac 上首次打开会被 Gatekeeper 拦（右键 →「打开」）。正式分发设 `HUANSHU_SIGN_IDENTITY`
  （Developer ID，自动开 hardened runtime）+ `HUANSHU_NOTARY_PROFILE`（`xcrun notarytool store-credentials` 的条目），
  脚本会公证并 `stapler staple` 到 DMG。
- `CFBundleName` 决定菜单栏第一项的名字（裸跑 `target/release/huanshu-native` 时是二进制名）；
  `CFBundleDevelopmentRegion = zh_CN`，系统自动加的菜单项才是中文。
- macOS 脚本保留用于本机打包；当前的 tag 发布流程**不跑 macOS**，DMG / zip 不会上传到 Release。
- 版本号只有一个来源：`apps/huanshu-native/Cargo.toml`（`CARGO_PKG_VERSION` → exe 版本资源与
  `CFBundleShortVersionString`，`package-native.ps1` 的安装包文件名也读它）。

### Linux 打包（`scripts/package-native-linux.sh`，pacman 包）

```bash
scripts/package-native-linux.sh               # 编辑器，产出到 dist-package/
scripts/package-native-linux.sh /tmp/pkgs     # 指定输出目录
scripts/package-native-linux.sh --player      # 独立播放器（huanshu-player）
scripts/package-native-linux.sh --player /tmp/pkgs
```

`cargo build --release -p huanshu-native` → `packaging/arch/PKGBUILD`（编辑器）或
`packaging/arch/player/PKGBUILD`（播放器）→ `dist-package/huanshu-<native|player>-<version>-<rel>-x86_64.pkg.tar.zst`
（另有 `-debug` 拆分包，可不装）。
安装：`sudo pacman -U huanshu-player-<版本>-1-x86_64.pkg.tar.zst`。
两个包并存，互不覆盖；播放器有独立的 `huanshu-player.desktop` 与 `StartupWMClass=huanshu-player`。

编辑器包里的东西：`/usr/bin/huanshu-native`、`/usr/share/applications/huanshu-native.desktop`
（`StartupWMClass=huanshu-native`，与窗口的 app id 一致）、`/usr/share/icons/hicolor/*/apps/`、
`/usr/share/licenses/huanshu-native/LICENSE`。播放器包里换成 `huanshu-player` 的同名条目。
依赖：Vulkan（GPUI 的 blade）、wayland、libxkbcommon、
fontconfig、xdg-desktop-portal（rfd 的文件面板）、noto-fonts-cjk（默认中文字体）。

- **PKGBUILD 里必须 `options=('!lto')`**：makepkg 默认给 `CFLAGS` 加 `-flto=auto`，
  而 sqlite3 / zstd 是 `cc` 编译的静态库，带 GCC LTO 的目标文件交给 `rust-lld` 链接会丢符号
  （`undefined symbol: sqlite3_*` / `ZSTD_*`），链接直接失败。
- **PKGBUILD 里不能有 `source()`**：仓库本体不进包，`build()` 里在仓库根跑 `cargo build`。
  `makepkg --cleanbuild` 会清 `$srcdir`（= PKGBUILD 所在目录），别把别的东西放那儿。

### 与被删除的 Tauri 版的关系

- 安装目录 `%LOCALAPPDATA%\HuanshuNative`、产品/卸载项「幻述（原生版）」，与旧 Tauri 版
  （`%LOCALAPPDATA%\Huanshu`、「幻述」）**完全分开**：装着旧版的用户升级后两个互不干扰，
  卸载本版也不会删掉旧版的数据。
- **数据目录共用**（不设 `HUANSHU_HOME` 时的真实数据路径），这是有意的：原生版是接替 Tauri 版的，
  项目必须留在原处。

### 必须记住的坑

1. **release 不弹控制台**：`main.rs` 的 `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`。
   Windows 子系统进程在父进程重定向句柄时 stderr 仍可读——`tools/drive.ps1` 依赖的
   `[coldstart]` 行（`Start-Process -RedirectStandardError`）与 `--export` 都不受影响（已实测）。
2. **exe 图标与版本资源在 `build.rs`**（winresource）：ico 是 `assets/app-icon/icon.ico`，
   多分辨率原样嵌入（id 1）；GPUI 的 Windows 后端从 `MAKEINTRESOURCE(1)` 读窗口/任务栏图标，
   没有 per-window 图标 API。中文产品名能正确进资源：winresource 写的 .rc 是 UTF-8 且带
   `#pragma code_page(65001)`，MSVC `rc.exe` 认。
3. **静态 CRT**：release 下 `/DEFAULTLIB:libcmt.lib` 等三条 link-arg，
   免安装版在干净机器上不需要 VC++ Redistributable；debug 保留动态 CRT（libcmtd 与预编译依赖冲突）。
4. **NSIS 脚本 ASCII-only**：PowerShell 5.1 与 makensis 都按 ANSI 读脚本。中文产品名「幻述（原生版）」
   在 `package-native.ps1` 里用码点构造、经 makensis 命令行 `-D` 传入（Windows 命令行是 UTF-16）。
5. 打包前关掉运行中的 huanshu-native（活映像占用，cargo 覆盖失败）；脚本内置 fail-fast 列出 pid。
6. **真机验证只在沙箱**（`HUANSHU_HOME`）：免安装 exe 与安装版都一样。安装版验收一轮
   「静默装 → 带沙箱启动 → 静默卸 → 查残留」，装/卸各一次就够，别反复。
7. **从 Windows 拷过来的仓库要先修行尾与权限**：拷贝会把文本文件变成 CRLF、把普通文件变成 755，
   `git status` 会显示几百个「已修改」（内容其实一样）。修法：文本文件统一转 LF（`.svg` 等也要），
   再按 `git ls-files -s` 把权限改回 644/755，最后 `git add -u` 刷新索引。

## Linux（Omarchy / Arch）本机适配

原生版在 Linux 上能跑（GPUI Kit 的 `gpui-pre-linux` 后端，Wayland 与 X11 都行），
下列几处是本机适配时改的：

- **默认字体**（`crates/slide-typst/src/lib.rs`）：Windows 微软雅黑 / macOS 苹方 /
  **Linux `Noto Sans CJK SC`**（`noto-fonts-cjk`，几乎所有发行版都有）。代码字体
  `Noto Sans Mono CJK SC` 等；数学字体走 `MATH_FONTS` 链，Typst 自己会回落到内嵌的
  New Computer Modern Math。界面字体兜底（`platform::UI_FALLBACK_FONT`）Linux 用 `Noto Sans`。
- **字体「装没装」的判断**（`crates/huanshu-core/src/fonts.rs`）：Windows 走 DirectWrite，
  macOS / Linux 走 fontdb（进程内缓存一次），任一本地化名都算命中。
- **窗口 app id**（`apps/huanshu-native/src/main.rs`）：Linux 设 `app_id = "huanshu-native"`
  并 `set_app_identity`，与 `.desktop` 文件的 `StartupWMClass` 对上，任务栏才有图标、窗口才分组。
- **文件对话框**：`rfd` 的 `AsyncFileDialog` 在 Linux 走 XDG portal（依赖 `xdg-desktop-portal`）。
- **数据目录**：不设 `HUANSHU_HOME` 时是 `~/.local/share/auto-slidev-studio`（数据）与
  `~/.config/auto-slidev-studio/bootstrap.json`（引导文件），与 Windows 的 `%LOCALAPPDATA%` 同构。
- **标题栏（自绘）**：`window_control_area` 在 Linux 后端是空实现，最小化 / 最大化 / 关闭在
  `widgets::title_bar` 里自己接 `on_mouse_down`（`prevent_default` + `stop_propagation`）与
  `on_click`（`minimize_window` / `zoom_window` / `remove_window`）；只有合成器声明支持的按钮才显示
  （Hyprland 不支持最小化，`window.window_controls()` 为假时隐藏）。拖窗仍走标题栏的
  `should_move` + `start_window_move`；标题栏里要接收点击的元素（正中文稿名）必须在 mouse down 时
  `stop_propagation`，否则移动几个像素就被当成拖窗。
- **跟随 Omarchy 主题**（`apps/huanshu-native/src/theme/system.rs`）：读
  `$XDG_STATE_HOME/omarchy/current/theme/colors.toml` 与同级的 `theme.name`（旧版回落到
  `~/.config/omarchy/current/`），把 Omarchy 的 background / panels / foreground / accent / ANSI 色
  映射成 `StudioColors` 与编辑器高亮；`theme::watch_system_theme` 每 800ms 轮询一次，主题一换就重新配色。
  设置页「外观与字体」的开关写 `app_settings.app_follow_system_theme`（Linux 默认开，其余平台默认关；
  数据库读失败时也按平台默认）。它**只改外壳配色与编辑器**——`Studio.theme` 仍是用户选的内置主题，
  幻灯片、缩略图、PDF / Typst 工程导出继续用那个主题，版式分支（terminal / editorial / 便签）也不变。
  不是 Omarchy（读不到 colors.toml）时静默退回内置配色。


<!-- code-review-graph MCP tools -->
## MCP Tools: code-review-graph

**IMPORTANT: This project has a knowledge graph. ALWAYS use the
code-review-graph MCP tools BEFORE using Grep/Glob/Read to explore
the codebase.** The graph is faster, cheaper (fewer tokens), and gives
you structural context (callers, dependents, test coverage) that file
scanning cannot.

### When to use graph tools FIRST

- **Exploring code**: `semantic_search_nodes` or `query_graph` instead of Grep
- **Understanding impact**: `get_impact_radius` instead of manually tracing imports
- **Code review**: `detect_changes` + `get_review_context` instead of reading entire files
- **Finding relationships**: `query_graph` with callers_of/callees_of/imports_of/tests_for
- **Architecture questions**: `get_architecture_overview` + `list_communities`

Fall back to Grep/Glob/Read **only** when the graph doesn't cover what you need.

### Key Tools

| Tool | Use when |
|------|----------|
| `detect_changes` | Reviewing code changes — gives risk-scored analysis |
| `get_review_context` | Need source snippets for review — token-efficient |
| `get_impact_radius` | Understanding blast radius of a change |
| `get_affected_flows` | Finding which execution paths are impacted |
| `query_graph` | Tracing callers, callees, imports, tests, dependencies |
| `semantic_search_nodes` | Finding functions/classes by name or keyword |
| `get_architecture_overview` | Understanding high-level codebase structure |
| `refactor_tool` | Planning renames, finding dead code |

### Workflow

1. The graph auto-updates on file changes (via hooks).
2. Use `detect_changes` for code review.
3. Use `get_affected_flows` to understand impact.
4. Use `query_graph` pattern="tests_for" to check coverage.
