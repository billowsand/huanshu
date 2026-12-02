## 下载（仅 Windows）

本次发布提供两个 Windows 安装包，可同时安装、互不覆盖：

- **幻述（原生版）**：`HuanshuNative_*_x64-setup.exe`
  - 完整编辑器：Markdown 文稿、AI 生成、幻灯片编辑器、演示、PDF / Typst 工程导出
  - 安装到 `%LOCALAPPDATA%\HuanshuNative`
- **幻述播放器**：`HuanshuPlayer_*_x64-setup.exe`
  - 只读播放 PDF 与 `.keynn` 工程包（含加密包）
  - 独立产品身份，安装到 `%LOCALAPPDATA%\HuanshuPlayer`
  - 自带字体设置：标题 / 副标题 / 正文 / 注释 / 数字 / 代码 / 数学等角色可搜索系统字体，
    改动立即重渲 `.keynn`；PDF 已是成品画面，不受影响

两个安装包都是 currentUser 作用域：静默安装 `/S`，卸载 `uninstall.exe /S`。
不需要 WebView2，也不需要 VC++ 运行库；Windows 10 及以上。

## 本次更新

- 新增独立播放器 `huanshu-player`：PDF / `.keynn` 播放、三种铺法、胶片条、全屏、最近打开、加密包密码框。
- 播放器字体设置：首页、播放控制条或 `--fonts` 打开，设置写入 `player.json`。
- 播放器修复：渲染失败页可重试、打开文件不再阻塞界面、`.keynn` 按项目比例定舞台并只迁移一次牌组。
- 编辑器侧包含 v2 元素层、表格页 / 引文页、数字看板等累积改动。

查看 [CHANGELOG](https://github.com/billowsand/huanshu/blob/master/CHANGELOG.md) 了解详细更新内容。
