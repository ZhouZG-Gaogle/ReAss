//! 简历助手：按岗位 JD 匹配个人经历，生成详略得当的针对性简历。
//!
//! 模块划分：
//! - model / store / crypto：数据模型、本地持久化、API Key 加密
//! - text / jd / matcher：离线规则引擎（分词、JD 解析、评分与详略排版）
//! - skills / llm / guard / pipeline：大模型技能、厂商接入、防幻觉校验、流程编排
//! - render / commands：导出与前端接口

pub mod commands;
pub mod crypto;
pub mod guard;
pub mod jd;
pub mod llm;
pub mod matcher;
pub mod model;
pub mod pipeline;
pub mod render;
pub mod skills;
pub mod store;
pub mod text;

use commands::AppState;
use std::sync::Mutex;
use store::Store;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("resume-assistant"));
            let store = Store::new(dir);
            store.ensure_dir()?;
            let (profile, warning) = store.load_profile();
            let settings = store.load_settings();
            let creds = store.load_creds();
            app.manage(AppState {
                store,
                profile: Mutex::new(profile),
                settings: Mutex::new(settings),
                creds: Mutex::new(creds),
                boot_warning: warning,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_profile,
            commands::export_profile,
            commands::import_profile,
            commands::save_settings,
            commands::save_subscription,
            commands::delete_subscription,
            commands::set_active_subscription,
            commands::test_subscription,
            commands::list_models,
            commands::generate,
            commands::export_resume,
            commands::resume_css,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
