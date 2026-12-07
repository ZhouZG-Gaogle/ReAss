// 在 Windows 发布版中不弹出控制台窗口。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    resume_assistant::run()
}
