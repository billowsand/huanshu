//! 幻述编辑器（`huanshu-native`）的进程入口。
//!
//! 实现在 [`huanshu_native::run`]（crate 是 lib + bin，播放器共用同一个 lib）。

// 发布版不弹控制台窗口：换回 Windows 子系统。
// 命令行模式（`--quit-after`、`--export-pdf`）不受影响——父进程重定向的 stdout/stderr
// 句柄照旧可写，`[coldstart]`、`[export]` 这些行仍在。debug 构建保留控制台，日志直接可见。
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

fn main() {
    huanshu_native::run();
}
