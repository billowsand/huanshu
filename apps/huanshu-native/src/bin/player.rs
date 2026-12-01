//! 幻术播放器（`huanshu-player`）的进程入口。
//!
//! 实现在 [`huanshu_native::player::run`]：只播 PDF 与 `.keynn`，不碰数据库。

// 发布版不弹控制台窗口；debug 构建保留控制台，`[player]` 日志直接可见。
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

fn main() {
    huanshu_native::player::run();
}
