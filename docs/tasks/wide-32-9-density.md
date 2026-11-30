# 任务：32:9 / 48:9 宽屏的内容密度与双栏组合

> 2026-11-30。起因：用户在本机生成的一副 32:9 牌组（23 页，`%LOCALAPPDATA%\auto-slidev-studio`）页面普遍
> 「空、稀、不好看」——16:9 的版式被整体拉宽，三张卡片横在一行、正文两行、上下各留一大片空白。
> 目标有两条：**生成时多写内容**、**宽屏组件不要空，允许把多个组件组合起来**（等价于两个 16:9 并排）。

## 结论

三层一起改，缺一层都不够：

1. **生成侧多写内容**（`generator/slides.rs::canvas_rules`，提示词里的 `Canvas:` 一条）
   - 32:9：4-6 张卡片 / 4-6 要点 / 4-6 步 / 3-5 阶段 / 4-6 列表项 / 4-6 时间线事件 / 4-6 对比项 /
     4-6 SWOT 条目 / 4-6 章节卡 / 5-8 目录项 / 4-5 left_items + 4-6 layers；
     每条正文 2-3 句（约 60-110 汉字），引用原文事实与数字，**不许以省略号结尾**。
   - 48:9 再高一档（5-8 / 80-140 字）。
   - `planning.rs` 的 enrich：`key_points` 16:9 1-6 / 32:9 3-8 / 48:9 4-10。
   - 上限同步放宽（否则模型写了也会被截掉）：`AspectRatio::wide_factor()` / `card_limit()` /
     `sequence_limit()`，`normalize.rs` 与 `validate.rs` 共用同一组公式。
2. **版式侧把标题挪成左栏**（`lib/components.typ::content-page` 的 `lead:`）：32:9 / 48:9 下标题、章节号、
   副标题进左侧 28%（48:9 22%）一栏，正文拿剩余宽度与整页高度——一页读起来像两个 16:9 面板并排。
   `media` 自己已经分文字/图片两栏，传 `lead: false`。`main.typ` 给宽屏另乘 1.12 / 1.2 的字号系数
   （`wide-type-boost`），稀疏页的字才不会显得小。
3. **分版式重排**（只看 `aspect-of(ctx)`，16:9 完全不变）：
   - `section_intro`：右侧改成整宽「章节议程」行（`row-card`，>6 张分两列），行高平分整页；
   - `center_grid`：左 hero（badge/标题/强调行/footer）+ 右 2×2 磁贴（>4 张 3 列）；
   - `feature_grid` / `outcome_grid`：卡片 >3 张换行成 3 列（48:9 4 列），两排铺满；
   - `split_layers`：右侧层级条改成等高卡片（`right-content-spread`），按整页高度平分；
   - `step_flow`：宽屏且 ≥4 步改竖向流程（节点列 + 整宽卡片），一行卡片只剩中间一条；
   - `media`：超宽时图片区一行等高铺开（前一轮已做）。

## 为什么不是「真的把两页合并成一张复合蓝图」

「两个 16:9 组件结合」可以有三种实现：新复合 kind（嵌套 blueprint）、生成时两页合一、或版式内的
**左标题栏 + 右组件**。前两种要改页数语义（单页重试、页码、Step2 看板、编辑器），代价远大于收益；
第三种用现有数据就能得到「两个 16:9 面板」的观感，而且每页仍然是一个可独立重试/编辑的 blueprint。
如果以后要做「左 feature_grid + 右 process」这种真正的异构组合，再引入 `composite` kind（需要
editor_schema、契约、嵌套校验、生成侧配对），不在本轮。

## 验收

- 基准牌组：用户真实 32:9 牌组**只读复制**到 `target/real-copy-home`（sqlite backup + media 拷贝），
  牌组快照 `target/verify/deck-3.json`。**绝不在真实数据目录里验证。**
- 离线逐页：`render_fixture --aspect ratio_32x9 --theme dark-yellow`；前后对比
  `target/verify/before-after-32.png`，全量 `target/verify/deck3-v8-sheet.png`；
  6 卡片的理想态用合成牌组 `target/verify/wide-probe.json` 验证（2×3 卡片、6 行议程、5 步竖排）。
- 真实应用：`HUANSHU_HOME=target/real-copy-home` 启动 debug 版并截图
  （`target/verify/real-shots/p5-real-0.png`，页面 5 已显示左标题 + 右卡片）。
- 16:9 不回归：改动前后的模板各渲染 `fixtures/all-layout-blueprints.json`（16:9 / dark-yellow）逐页
  像素对比，**18 个已注册版式全部 identical**（`media` 那页是因为基线里旧 `main.typ` 还没有 media，
  渲染成占位页）。
- 测试：`wide_pages_put_the_header_beside_the_body`（左标题栏）、`wide_canvases_ask_for_more_content_than_they_allow`
  （提示词数量）、`wide_pages_keep_more_cards` / `wide_sequences_grow_by_two_slots`（上限）；
  core 166 + slide-typst 全部 + native 89 通过。

## 后续

- 真实生成一轮（需模型）确认提示词确实让 LLM 写满 5-6 张卡片、正文 60-110 字；现有牌组是旧数据，
  版式只能把 3 张卡片排得更好看，无法变出内容。
- 48:9 同理已验证不溢出，但内容要求更高（5-8 卡片），实际效果需要一次 48:9 生成。
- `center_grid` 5 张时最后一排左对齐（CSS grid 行为），可考虑让最后一行居中。
- `process` 仍是整宽标题 + 横向阶段（与左标题栏的页面节奏不同），如果需要统一可以再接一次。
- `media` 页沿用「contain、位图不放大到超过原始像素」，宽屏上用户上传的小图会显得小；要做「cover / 放大到
  格宽」得先给 `SlideBlueprint` 加每张图的 `fit` 字段（P2）。

## 真机生成验收：40 分钟讲稿（2026-11-30）

用 `cargo run -p huanshu-core --example generate_deck -- target\gen-home <讲稿> "讲稿40分钟 32-9" ratio_32x9 dark-yellow`
把 `讲稿_40分钟版_大模型等关键技术.md` 生成成 19 页（封面 + 提纲总览 + 16 个内容页 + 结尾；讲稿的「第 1 页 封面」
交给封面模板，「第 17 页 收束」保留为内容页；附录表格不进牌组）。qwen3.8-flash、并发 4，约 95 秒。

实测发现并修掉的问题：

- **提示词要 60-110 字，`normalize_lengths` 却在 70/72 字截断**，生成的正文、层级说明、SWOT 条目全以省略号结尾。
  长度预算现在按 `wide_factor()` 放宽（见上），19 页零省略号（`wide_pages_keep_longer_bodies` 守护）。
- **4 张卡片按 3 列排会变成 3+1**，右下空一格；宽屏改成 4 张 2×2、5-6 张 3 列且最后一行居中。
- 进程内记住嵌入服务商批上限，16 页只在前 4 个并发任务各撞一次 400（原来每页一次）。

交付物（都在 `target/verify/`）：`lecture-32x9.pdf`（19 页，应用字体）、`lecture-32x9.keynn`（可导入应用）、
`lecture-final-sheet.png`（全页联系表）、`lecture-final-png/`（逐页 3840×1080）、`final-shots/p4-0.png`（应用内预览）。
