//! Tauri 命令：前端与后端之间的全部接口。

use crate::crypto;
use crate::jd;
use crate::llm::{self, ProviderDef, ResolvedSub};
use crate::matcher::{self, MatchOptions};
use crate::model::*;
use crate::pipeline::{self, GenerateOptions};
use crate::render;
use crate::skills;
use crate::store::{write_atomic, Credentials, Settings, Store, Subscription, SAMPLE_JDS};
use crate::text::truncate_chars;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::State;

pub struct AppState {
    pub store: Store,
    pub profile: Mutex<Profile>,
    pub settings: Mutex<Settings>,
    pub creds: Mutex<Credentials>,
    pub boot_warning: Option<String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ───────────────────────────── 启动与经历库 ─────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub stage: String,
    pub mandatory: bool,
    pub enabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paths {
    pub data_dir: String,
    pub profile_file: String,
    pub settings_file: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleJd {
    pub title: String,
    pub text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub profile: Profile,
    pub settings: Settings,
    pub providers: Vec<ProviderDef>,
    pub skills: Vec<SkillInfo>,
    pub paths: Paths,
    pub samples: Vec<SampleJd>,
    pub warning: Option<String>,
    pub resume_css: String,
}

#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Bootstrap {
    let profile = lock(&state.profile).clone();
    let settings = lock(&state.settings).clone();
    let skills = skills::all_skills()
        .iter()
        .map(|s| SkillInfo {
            id: s.id.clone(),
            name: s.name.clone(),
            description: s.description.clone(),
            stage: s.stage.clone(),
            mandatory: s.mandatory,
            enabled: s.mandatory || !settings.disabled_skills.contains(&s.id),
        })
        .collect();
    Bootstrap {
        profile,
        settings,
        providers: llm::providers(),
        skills,
        paths: Paths {
            data_dir: state.store.dir.display().to_string(),
            profile_file: state.store.profile_path().display().to_string(),
            settings_file: state.store.settings_path().display().to_string(),
        },
        samples: SAMPLE_JDS
            .iter()
            .map(|(t, text)| SampleJd {
                title: (*t).to_string(),
                text: (*text).to_string(),
            })
            .collect(),
        warning: state.boot_warning.clone(),
        resume_css: render::RESUME_CSS.to_string(),
    }
}

#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, profile: Profile) -> Result<Profile, String> {
    let mut p = profile;
    p.normalize();
    p.is_sample = false;
    state.store.save_profile(&p)?;
    *lock(&state.profile) = p.clone();
    Ok(p)
}

#[tauri::command]
pub fn export_profile(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let p = lock(&state.profile).clone();
    let text = serde_json::to_string_pretty(&p).map_err(|e| format!("序列化失败：{}", e))?;
    write_atomic(Path::new(&path), &text)
}

#[tauri::command]
pub fn import_profile(state: State<'_, AppState>, path: String) -> Result<Profile, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读取文件失败：{}", e))?;
    let mut p: Profile =
        serde_json::from_str(&text).map_err(|e| format!("文件不是合法的经历库 JSON：{}", e))?;
    p.normalize();
    p.is_sample = false;
    state.store.save_profile(&p)?;
    *lock(&state.profile) = p.clone();
    Ok(p)
}

// ───────────────────────────── 设置与订阅 ─────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionInput {
    pub id: Option<String>,
    pub provider: String,
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

fn sanitize_settings(mut s: Settings) -> Settings {
    if !matches!(s.engine.as_str(), "auto" | "llm" | "offline") {
        s.engine = "auto".to_string();
    }
    s.budget = s.budget.clamp(6, 40);
    s.max_projects = s.max_projects.clamp(0, 8);
    let mandatory: Vec<String> = skills::all_skills()
        .iter()
        .filter(|k| k.mandatory)
        .map(|k| k.id.clone())
        .collect();
    s.disabled_skills.retain(|id| !mandatory.contains(id));
    s.custom_rules = s.custom_rules.chars().take(800).collect();
    if !s
        .subscriptions
        .iter()
        .any(|x| Some(&x.id) == s.active_subscription.as_ref())
    {
        s.active_subscription = s.subscriptions.first().map(|x| x.id.clone());
    }
    s
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let s = sanitize_settings(settings);
    state.store.save_settings(&s)?;
    *lock(&state.settings) = s.clone();
    Ok(s)
}

fn simple_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("sub-{:x}", ms)
}

fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        "••••".to_string()
    } else {
        format!(
            "••••{}",
            chars[chars.len() - 4..].iter().collect::<String>()
        )
    }
}

#[tauri::command]
pub fn save_subscription(
    state: State<'_, AppState>,
    sub: SubscriptionInput,
) -> Result<Settings, String> {
    let def =
        llm::provider(&sub.provider).ok_or_else(|| format!("未知的模型厂商：{}", sub.provider))?;
    let id = sub
        .id
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(simple_id);
    let key = sub.api_key.clone().unwrap_or_default().trim().to_string();

    let mut settings = lock(&state.settings).clone();
    let mut creds = lock(&state.creds).clone();
    let mut has_key = creds.keys.contains_key(&id);
    let mut key_hint = settings
        .subscriptions
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.key_hint.clone())
        .unwrap_or_default();
    if !key.is_empty() {
        creds.keys.insert(id.clone(), crypto::encrypt(&key)?);
        has_key = true;
        key_hint = mask_key(&key);
    }
    let entry = Subscription {
        id: id.clone(),
        provider: def.id.clone(),
        name: sub.name.trim().to_string(),
        base_url: if sub.base_url.trim().is_empty() {
            def.base_url.clone()
        } else {
            sub.base_url.trim().to_string()
        },
        model: sub.model.trim().to_string(),
        has_key,
        key_hint,
    };
    match settings.subscriptions.iter_mut().find(|s| s.id == id) {
        Some(slot) => *slot = entry,
        None => settings.subscriptions.push(entry),
    }
    if settings.active_subscription.is_none() {
        settings.active_subscription = Some(id);
    }
    state.store.save_creds(&creds)?;
    state.store.save_settings(&settings)?;
    *lock(&state.creds) = creds;
    *lock(&state.settings) = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn delete_subscription(state: State<'_, AppState>, id: String) -> Result<Settings, String> {
    let mut settings = lock(&state.settings).clone();
    let mut creds = lock(&state.creds).clone();
    settings.subscriptions.retain(|s| s.id != id);
    creds.keys.remove(&id);
    if settings.active_subscription.as_deref() == Some(id.as_str()) {
        settings.active_subscription = settings.subscriptions.first().map(|s| s.id.clone());
    }
    state.store.save_creds(&creds)?;
    state.store.save_settings(&settings)?;
    *lock(&state.creds) = creds;
    *lock(&state.settings) = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn set_active_subscription(state: State<'_, AppState>, id: String) -> Result<Settings, String> {
    let mut settings = lock(&state.settings).clone();
    if !settings.subscriptions.iter().any(|s| s.id == id) {
        return Err("订阅不存在".to_string());
    }
    settings.active_subscription = Some(id);
    state.store.save_settings(&settings)?;
    *lock(&state.settings) = settings.clone();
    Ok(settings)
}

fn resolve_sub(state: &AppState, input: &SubscriptionInput) -> Result<ResolvedSub, String> {
    let def = llm::provider(&input.provider)
        .ok_or_else(|| format!("未知的模型厂商：{}", input.provider))?;
    let base_url = if input.base_url.trim().is_empty() {
        def.base_url.clone()
    } else {
        input.base_url.trim().to_string()
    };
    if base_url.is_empty() {
        return Err("请填写接口地址".to_string());
    }
    let mut api_key = input.api_key.clone().unwrap_or_default().trim().to_string();
    if api_key.is_empty() {
        if let Some(id) = input.id.as_deref().filter(|s| !s.is_empty()) {
            let creds = lock(&state.creds);
            api_key = state.store.key_for(&creds, id)?;
        }
    }
    if def.needs_key && api_key.is_empty() {
        return Err(format!("{} 尚未填写 API Key", def.name));
    }
    if input.model.trim().is_empty() {
        return Err("请填写模型名称".to_string());
    }
    Ok(ResolvedSub {
        def,
        base_url,
        model: input.model.trim().to_string(),
        api_key,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub ok: bool,
    pub message: String,
    pub latency_ms: u64,
    pub models: Vec<String>,
}

#[tauri::command]
pub async fn test_subscription(
    state: State<'_, AppState>,
    sub: SubscriptionInput,
) -> Result<TestResult, String> {
    let resolved = resolve_sub(state.inner(), &sub)?;
    let started = Instant::now();
    let reply = llm::complete(
        &resolved,
        "你是一个连通性测试助手。",
        "请只回复两个字母：OK",
        64,
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match reply {
        Ok(c) => {
            let models = llm::list_models(&resolved).await.unwrap_or_default();
            Ok(TestResult {
                ok: true,
                message: format!("连接成功，模型返回：{}", truncate_chars(c.text.trim(), 40)),
                latency_ms,
                models,
            })
        }
        Err(e) => Ok(TestResult {
            ok: false,
            message: e.to_string(),
            latency_ms,
            models: Vec::new(),
        }),
    }
}

#[tauri::command]
pub async fn list_models(
    state: State<'_, AppState>,
    sub: SubscriptionInput,
) -> Result<Vec<String>, String> {
    let resolved = resolve_sub(state.inner(), &sub)?;
    llm::list_models(&resolved).await.map_err(|e| e.to_string())
}

// ───────────────────────────── 生成 ─────────────────────────────

fn fill_stats(stats: &mut Stats, analysis: &JdAnalysis) {
    stats.keywords_matched = analysis.keywords.iter().filter(|k| k.matched).count();
    stats.keywords_total = analysis.keywords.len();
    stats.requirements_covered = analysis.requirements.iter().filter(|r| r.covered).count();
    stats.requirements_total = analysis.requirements.len();
}

#[tauri::command]
pub async fn generate(
    state: State<'_, AppState>,
    jd: String,
    options: GenerateOptions,
) -> Result<GenerateResult, String> {
    let jd = jd.trim().to_string();
    if jd.is_empty() {
        return Err("请先粘贴岗位 JD".to_string());
    }
    if jd.chars().count() < 20 {
        return Err("JD 内容过短，请粘贴完整的岗位职责与任职要求".to_string());
    }
    let profile = lock(&state.profile).clone();
    let settings = lock(&state.settings).clone();
    let mut analysis = jd::analyze_jd(&jd, &profile);
    let opts = MatchOptions {
        budget: settings.budget.clamp(6, 40) as usize,
        keep_all_work: settings.keep_all_work,
        max_projects: settings.max_projects.clamp(0, 8) as usize,
        education_first: settings.education_first,
        show_summary: settings.show_summary,
        force_include: options.force_include.clone(),
        force_exclude: options.force_exclude.clone(),
    };
    // 离线规则引擎始终先跑一遍：它既是基线，也是大模型失败时的回退方案。
    let offline = matcher::build(&profile, &mut analysis, &opts);
    let mut warnings: Vec<String> = analysis.injection_warnings.clone();
    let mut result = GenerateResult {
        engine: "offline".to_string(),
        engine_label: "离线规则模式".to_string(),
        fallback_reason: None,
        match_score: offline.match_score,
        analysis,
        resume: offline.resume.clone(),
        gaps: offline.gaps.clone(),
        notes: offline.notes.clone(),
        warnings: Vec::new(),
        stats: offline.stats.clone(),
        llm: None,
    };

    let pref = options.engine.as_str();
    if pref != "offline" {
        let active = settings
            .active_subscription
            .as_ref()
            .and_then(|id| settings.subscriptions.iter().find(|s| &s.id == id))
            .cloned();
        let (resolved, reason) = match active {
            None => (None, "未配置大模型订阅".to_string()),
            Some(s) => {
                let input = SubscriptionInput {
                    id: Some(s.id),
                    provider: s.provider,
                    name: s.name,
                    base_url: s.base_url,
                    model: s.model,
                    api_key: None,
                };
                match resolve_sub(state.inner(), &input) {
                    Ok(r) => (Some(r), String::new()),
                    Err(e) => (None, e),
                }
            }
        };
        match resolved {
            None => {
                // 「自动」模式下没有订阅就是正常状态，不提示；明确选了「大模型」才提示。
                if pref == "llm" {
                    result.fallback_reason = Some(format!("{}，已改用离线规则模式", reason));
                }
            }
            Some(sub) => {
                match pipeline::run_llm(
                    &profile,
                    &jd,
                    &result.analysis,
                    &offline,
                    &opts,
                    &sub,
                    &settings.disabled_skills,
                    &settings.custom_rules,
                )
                .await
                {
                    Ok(run) => {
                        result.engine = "llm".to_string();
                        result.engine_label = format!("大模型 · {} · {}", sub.def.name, sub.model);
                        result.resume = run.merged.resume;
                        result.gaps = run.merged.gaps;
                        result.notes = run.merged.notes;
                        if result.analysis.title.is_empty() {
                            if let Some(t) = run.merged.title {
                                result.analysis.title = t;
                            }
                        }
                        warnings.extend(run.merged.warnings);
                        result.stats = pipeline::stats_from(&result.resume, opts.budget);
                        fill_stats(&mut result.stats, &result.analysis);
                        result.llm = Some(run.meta);
                    }
                    Err(e) => {
                        result.fallback_reason =
                            Some(format!("大模型调用失败，已改用离线规则模式：{}", e));
                    }
                }
            }
        }
    }

    result.warnings = warnings;
    Ok(result)
}

// ───────────────────────────── 导出 ─────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub format: String,
    pub resume: TailoredResume,
    pub highlight: bool,
    pub title: String,
    pub path: String,
}

#[tauri::command]
pub fn export_resume(payload: ExportPayload) -> Result<String, String> {
    let content = match payload.format.as_str() {
        "html" => render::render_html(&payload.resume, &payload.title, payload.highlight),
        "markdown" => render::render_markdown(&payload.resume),
        "json" => serde_json::to_string_pretty(&payload.resume)
            .map_err(|e| format!("序列化失败：{}", e))?,
        other => return Err(format!("不支持的导出格式：{}", other)),
    };
    write_atomic(Path::new(&payload.path), &content)?;
    Ok(payload.path)
}

#[tauri::command]
pub fn resume_css() -> String {
    render::RESUME_CSS.to_string()
}
