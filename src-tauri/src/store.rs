//! 本地持久化：经历库、设置、凭据。全部保存在应用数据目录下的 JSON 文件中。

use crate::crypto;
use crate::model::Profile;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const EXAMPLE_PROFILE: &str = include_str!("../resources/profile.example.json");
pub const SAMPLE_JDS: &[(&str, &str)] = &[
    (
        "高级后端工程师（Go / 高并发）",
        include_str!("../resources/sample-jd-backend.txt"),
    ),
    (
        "AI 应用工程师",
        include_str!("../resources/sample-jd-ai.txt"),
    ),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// auto 优先大模型 / llm 仅大模型 / offline 仅离线规则
    pub engine: String,
    pub subscriptions: Vec<Subscription>,
    pub active_subscription: Option<String>,
    /// 全文要点预算。
    pub budget: u32,
    pub keep_all_work: bool,
    pub max_projects: u32,
    /// 教育背景排在工作经历之前。
    pub education_first: bool,
    /// 在简历开头输出「个人总结」。
    pub show_summary: bool,
    pub disabled_skills: Vec<String>,
    pub custom_rules: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: "auto".to_string(),
            subscriptions: Vec::new(),
            active_subscription: None,
            budget: 16,
            keep_all_work: true,
            max_projects: 3,
            education_first: true,
            show_summary: false,
            disabled_skills: Vec::new(),
            custom_rules: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Subscription {
    pub id: String,
    pub provider: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub has_key: bool,
    pub key_hint: String,
}

/// 订阅 ID → 加密后的 API Key。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Credentials {
    pub keys: HashMap<String, String>,
}

pub struct Store {
    pub dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir }
    }

    pub fn profile_path(&self) -> PathBuf {
        self.dir.join("profile.json")
    }

    pub fn settings_path(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn creds_path(&self) -> PathBuf {
        self.dir.join("credentials.json")
    }

    pub fn ensure_dir(&self) -> Result<(), String> {
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("无法创建数据目录 {}：{}", self.dir.display(), e))
    }

    /// 载入经历库。文件不存在时写入内置示例；文件损坏时备份并回退到示例。
    pub fn load_profile(&self) -> (Profile, Option<String>) {
        let path = self.profile_path();
        if !path.exists() {
            let p = example_profile();
            let _ = self.save_profile(&p);
            return (p, None);
        }
        let parsed = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Profile>(&s).ok());
        match parsed {
            Some(mut p) => {
                p.normalize();
                (p, None)
            }
            None => {
                let _ = fs::rename(&path, self.dir.join("profile.json.bak"));
                let p = example_profile();
                let _ = self.save_profile(&p);
                (
                    p,
                    Some(
                        "经历库文件无法解析，已备份为 profile.json.bak，并载入示例数据".to_string(),
                    ),
                )
            }
        }
    }

    pub fn save_profile(&self, p: &Profile) -> Result<(), String> {
        let text = serde_json::to_string_pretty(p).map_err(|e| format!("序列化失败：{}", e))?;
        write_atomic(&self.profile_path(), &text)
    }

    pub fn load_settings(&self) -> Settings {
        fs::read_to_string(self.settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        let text = serde_json::to_string_pretty(s).map_err(|e| format!("序列化失败：{}", e))?;
        write_atomic(&self.settings_path(), &text)
    }

    pub fn load_creds(&self) -> Credentials {
        fs::read_to_string(self.creds_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Credentials>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_creds(&self, c: &Credentials) -> Result<(), String> {
        let text = serde_json::to_string_pretty(c).map_err(|e| format!("序列化失败：{}", e))?;
        write_atomic(&self.creds_path(), &text)
    }

    pub fn key_for(&self, creds: &Credentials, id: &str) -> Result<String, String> {
        match creds.keys.get(id) {
            Some(enc) => crypto::decrypt(enc),
            None => Ok(String::new()),
        }
    }
}

fn example_profile() -> Profile {
    let mut p: Profile = serde_json::from_str(EXAMPLE_PROFILE).unwrap_or_default();
    p.normalize();
    p.is_sample = true;
    p
}

/// 先写临时文件再替换，避免中途失败损坏原文件。
pub fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("无法创建目录 {}：{}", parent.display(), e))?;
        }
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content).map_err(|e| format!("写入 {} 失败：{}", path.display(), e))?;
    fs::rename(&tmp, path).map_err(|e| format!("写入 {} 失败：{}", path.display(), e))?;
    Ok(())
}
