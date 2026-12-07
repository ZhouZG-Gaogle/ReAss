//! 数据模型：经历库（Profile）、JD 解析结果、针对岗位的简历（TailoredResume）。
//! 前端与后端通过这些结构以 camelCase JSON 交换数据。

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

// ───────────────────────────── 经历库 ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub basics: Basics,
    pub work: Vec<WorkItem>,
    pub projects: Vec<ProjectItem>,
    pub education: Vec<EducationItem>,
    pub skills: Vec<SkillGroup>,
    pub extras: Vec<ExtraItem>,
    /// 是否仍是内置示例数据（界面据此提示用户替换）。
    pub is_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Basics {
    pub name: String,
    /// 一句话定位，如「后端工程师 · 6 年」。
    pub headline: String,
    pub phone: String,
    pub email: String,
    pub location: String,
    pub website: String,
    pub github: String,
    /// 证件照（data:image/... 的 data URL，可为空）。
    pub photo: String,
    /// 联系方式一行的补充内容，显示在最前面（如「中共党员」）。
    pub custom_contact: String,
    /// 通用个人总结（不针对具体岗位）。
    pub summary: String,
    /// 手动指定工作年限；为空则按工作经历时间段计算。
    pub years_of_experience: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Bullet {
    pub id: String,
    pub text: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkItem {
    pub id: String,
    pub company: String,
    pub title: String,
    pub department: String,
    pub location: String,
    pub start: String,
    pub end: String,
    /// 一句话概述（用于「简述」级别的压缩展示）。
    pub summary: String,
    pub tags: Vec<String>,
    pub bullets: Vec<Bullet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectItem {
    pub id: String,
    pub name: String,
    pub role: String,
    pub organization: String,
    pub start: String,
    pub end: String,
    pub link: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub bullets: Vec<Bullet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EducationItem {
    pub id: String,
    pub school: String,
    pub degree: String,
    pub major: String,
    pub start: String,
    pub end: String,
    pub gpa: String,
    pub honors: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SkillGroup {
    pub id: String,
    pub category: String,
    pub items: Vec<String>,
}

/// 证书、奖项、开源、语言等其他信息。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtraItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub period: String,
    pub detail: String,
}

impl Profile {
    /// 清理空白、补全稳定 ID（w1 / w1.b2 / p1 / e1 / s1 / x1）。
    pub fn normalize(&mut self) {
        trim(&mut self.basics.name);
        trim(&mut self.basics.headline);
        trim(&mut self.basics.phone);
        trim(&mut self.basics.email);
        trim(&mut self.basics.location);
        trim(&mut self.basics.website);
        trim(&mut self.basics.github);
        trim(&mut self.basics.photo);
        trim(&mut self.basics.custom_contact);
        if !self.basics.photo.is_empty() && !self.basics.photo.starts_with("data:image/") {
            self.basics.photo.clear();
        }
        trim(&mut self.basics.summary);
        if self.basics.years_of_experience.map_or(false, |y| y <= 0.0) {
            self.basics.years_of_experience = None;
        }

        let mut work_ids: Vec<&mut String> = self.work.iter_mut().map(|w| &mut w.id).collect();
        dedupe_ids(&mut work_ids);
        fill_item_ids(&mut work_ids, "w");
        drop(work_ids);
        for w in self.work.iter_mut() {
            trim(&mut w.company);
            trim(&mut w.title);
            trim(&mut w.department);
            trim(&mut w.location);
            trim(&mut w.start);
            trim(&mut w.end);
            trim(&mut w.summary);
            clean_tags(&mut w.tags);
            clean_bullets(&mut w.id, &mut w.bullets);
        }

        let mut project_ids: Vec<&mut String> =
            self.projects.iter_mut().map(|p| &mut p.id).collect();
        dedupe_ids(&mut project_ids);
        fill_item_ids(&mut project_ids, "p");
        drop(project_ids);
        for p in self.projects.iter_mut() {
            trim(&mut p.name);
            trim(&mut p.role);
            trim(&mut p.organization);
            trim(&mut p.start);
            trim(&mut p.end);
            trim(&mut p.link);
            trim(&mut p.summary);
            clean_tags(&mut p.tags);
            clean_bullets(&mut p.id, &mut p.bullets);
        }

        let mut edu_ids: Vec<&mut String> = self.education.iter_mut().map(|e| &mut e.id).collect();
        dedupe_ids(&mut edu_ids);
        fill_item_ids(&mut edu_ids, "e");
        drop(edu_ids);
        let mut skill_ids: Vec<&mut String> = self.skills.iter_mut().map(|s| &mut s.id).collect();
        dedupe_ids(&mut skill_ids);
        fill_item_ids(&mut skill_ids, "s");
        drop(skill_ids);
        let mut extra_ids: Vec<&mut String> = self.extras.iter_mut().map(|x| &mut x.id).collect();
        dedupe_ids(&mut extra_ids);
        fill_item_ids(&mut extra_ids, "x");
        drop(extra_ids);
        for e in self.education.iter_mut() {
            trim(&mut e.school);
            trim(&mut e.degree);
            trim(&mut e.major);
            trim(&mut e.start);
            trim(&mut e.end);
            trim(&mut e.gpa);
            trim(&mut e.honors);
        }
        for s in self.skills.iter_mut() {
            trim(&mut s.category);
            s.items = s
                .items
                .iter()
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
        }
        for x in self.extras.iter_mut() {
            trim(&mut x.category);
            trim(&mut x.title);
            trim(&mut x.period);
            trim(&mut x.detail);
        }
    }

    /// 工作年限（年）。优先使用手动填写值，否则按工作经历时间段的并集计算。
    pub fn total_years(&self) -> f32 {
        if let Some(y) = self.basics.years_of_experience {
            if y > 0.0 {
                return y;
            }
        }
        let now = today_ym();
        let mut intervals: Vec<(i32, i32)> = Vec::new();
        for w in &self.work {
            let start = parse_ym(&w.start, 1);
            let end = if is_current(&w.end) {
                Some(now)
            } else {
                parse_ym(&w.end, 12)
            };
            if let (Some(s), Some(e)) = (start, end) {
                let a = s.0 * 12 + s.1 as i32;
                let b = e.0 * 12 + e.1 as i32 + 1;
                if b > a {
                    intervals.push((a, b));
                }
            }
        }
        if intervals.is_empty() {
            return 0.0;
        }
        intervals.sort();
        let mut total = 0i32;
        let mut cur = intervals[0];
        for iv in &intervals[1..] {
            if iv.0 <= cur.1 {
                cur.1 = cur.1.max(iv.1);
            } else {
                total += cur.1 - cur.0;
                cur = *iv;
            }
        }
        total += cur.1 - cur.0;
        total as f32 / 12.0
    }

    /// 最高学历等级：0 未知，1 大专，2 本科，3 硕士，4 博士。
    pub fn highest_degree(&self) -> u8 {
        self.education
            .iter()
            .filter_map(|e| detect_degree(&e.degree))
            .max()
            .unwrap_or(0)
    }

    /// 经历库全文（用于校验大模型输出中的数字是否有出处）。
    pub fn full_text(&self) -> String {
        let mut s = String::new();
        let b = &self.basics;
        for part in [&b.name, &b.headline, &b.summary, &b.location] {
            s.push_str(part);
            s.push(' ');
        }
        for w in &self.work {
            for part in [
                &w.company,
                &w.title,
                &w.department,
                &w.summary,
                &w.start,
                &w.end,
            ] {
                s.push_str(part);
                s.push(' ');
            }
            for t in &w.tags {
                s.push_str(t);
                s.push(' ');
            }
            for bl in &w.bullets {
                s.push_str(&bl.text);
                s.push(' ');
            }
        }
        for p in &self.projects {
            for part in [
                &p.name,
                &p.role,
                &p.organization,
                &p.summary,
                &p.start,
                &p.end,
                &p.link,
            ] {
                s.push_str(part);
                s.push(' ');
            }
            for t in &p.tags {
                s.push_str(t);
                s.push(' ');
            }
            for bl in &p.bullets {
                s.push_str(&bl.text);
                s.push(' ');
            }
        }
        for e in &self.education {
            for part in [
                &e.school, &e.degree, &e.major, &e.start, &e.end, &e.gpa, &e.honors,
            ] {
                s.push_str(part);
                s.push(' ');
            }
        }
        for g in &self.skills {
            s.push_str(&g.category);
            s.push(' ');
            for i in &g.items {
                s.push_str(i);
                s.push(' ');
            }
        }
        for x in &self.extras {
            for part in [&x.category, &x.title, &x.period, &x.detail] {
                s.push_str(part);
                s.push(' ');
            }
        }
        s
    }
}

fn trim(s: &mut String) {
    let t = s.trim();
    if t.len() != s.len() {
        *s = t.to_string();
    }
}

fn clean_tags(tags: &mut Vec<String>) {
    let mut seen = HashSet::new();
    tags.retain_mut(|t| {
        let v = t.trim().to_string();
        if v.is_empty() {
            return false;
        }
        *t = v;
        seen.insert(t.clone())
    });
}

fn clean_bullets(item_id: &str, bullets: &mut Vec<Bullet>) {
    bullets.retain_mut(|b| {
        let t = b.text.trim().to_string();
        if t.is_empty() {
            return false;
        }
        b.text = t;
        clean_tags(&mut b.tags);
        // 要点 ID 必须属于所属经历，否则重新分配。
        if !b.id.starts_with(&format!("{}.", item_id)) {
            b.id.clear();
        }
        true
    });
    dedupe_ids(&mut bullets.iter_mut().map(|b| &mut b.id).collect::<Vec<_>>());
    fill_bullet_ids(
        item_id,
        &mut bullets.iter_mut().map(|b| &mut b.id).collect::<Vec<_>>(),
    );
}

fn dedupe_ids(ids: &mut [&mut String]) {
    let mut seen: HashSet<String> = HashSet::new();
    for id in ids.iter_mut() {
        if !id.is_empty() && !seen.insert((*id).clone()) {
            id.clear();
        }
    }
}

fn fill_item_ids(ids: &mut [&mut String], prefix: &str) {
    let mut used: HashSet<String> = ids.iter().map(|s| (**s).clone()).collect();
    let mut n = 1usize;
    for id in ids.iter_mut() {
        if id.is_empty() {
            loop {
                let cand = format!("{}{}", prefix, n);
                n += 1;
                if used.insert(cand.clone()) {
                    **id = cand;
                    break;
                }
            }
        }
    }
}

fn fill_bullet_ids(item_id: &str, ids: &mut [&mut String]) {
    let mut used: HashSet<String> = ids.iter().map(|s| (**s).clone()).collect();
    let mut n = 1usize;
    for id in ids.iter_mut() {
        if id.is_empty() {
            loop {
                let cand = format!("{}.b{}", item_id, n);
                n += 1;
                if used.insert(cand.clone()) {
                    **id = cand;
                    break;
                }
            }
        }
    }
}

pub fn is_current(end: &str) -> bool {
    let t = end.trim();
    if t.is_empty() {
        return true;
    }
    let lower = t.to_lowercase();
    ["至今", "现在", "目前", "在职", "present", "current", "now"]
        .iter()
        .any(|k| lower.contains(k))
}

/// 从 "2021-03" / "2021.3" / "2021年3月" / "2021" 中解析年月；缺月份时用 `default_month`。
pub fn parse_ym(s: &str, default_month: u32) -> Option<(i32, u32)> {
    let caps = crate::text::YM_RE.captures(s)?;
    let year: i32 = caps.get(1)?.as_str().parse().ok()?;
    let month = caps
        .get(2)
        .and_then(|m| m.as_str().parse::<u32>().ok())
        .filter(|m| (1..=12).contains(m))
        .unwrap_or(default_month);
    Some((year, month))
}

pub fn today_ym() -> (i32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    // Howard Hinnant 的 civil_from_days 算法
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32)
}

/// 统一时间段写法："2021.03 – 至今"。
pub fn format_period(start: &str, end: &str) -> String {
    let s = normalize_date(start);
    let e = if is_current(end) {
        "至今".to_string()
    } else {
        normalize_date(end)
    };
    match (s.is_empty(), e.is_empty()) {
        (true, true) => String::new(),
        (true, false) => e,
        (false, true) => s,
        (false, false) => format!("{}——{}", s, e),
    }
}

fn normalize_date(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return String::new();
    }
    match parse_ym(t, 0) {
        Some((y, 0)) => format!("{}", y),
        Some((y, m)) => format!("{}.{:02}", y, m),
        None => t.to_string(),
    }
}

pub fn detect_degree(s: &str) -> Option<u8> {
    let t = s.trim();
    if t.contains("博士") {
        Some(4)
    } else if t.contains("硕士") || t.contains("研究生") || t.contains("MBA") || t.contains("EMBA")
    {
        Some(3)
    } else if t.contains("本科") || t.contains("学士") {
        Some(2)
    } else if t.contains("大专") || t.contains("专科") {
        Some(1)
    } else {
        None
    }
}

pub fn degree_name(level: u8) -> &'static str {
    match level {
        1 => "大专",
        2 => "本科",
        3 => "硕士",
        4 => "博士",
        _ => "未填写",
    }
}

// ───────────────────────────── JD 解析 ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JdAnalysis {
    pub title: String,
    pub requirements: Vec<Requirement>,
    pub keywords: Vec<Keyword>,
    pub hard: Vec<HardConstraint>,
    pub signals: Vec<String>,
    pub injection_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    /// duty 岗位职责 / must 任职要求 / nice 加分项
    pub kind: String,
    pub weight: f32,
    pub keywords: Vec<String>,
    pub coverage: f32,
    pub covered: bool,
    pub evidence: Option<Evidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Evidence {
    pub item_id: String,
    pub item_title: String,
    pub bullet_id: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Keyword {
    /// 展示用的词形。
    pub term: String,
    /// 归一化后的匹配键（同义词合并到同一个键）。
    pub key: String,
    /// 0–1 的相对权重。
    pub weight: f32,
    /// skill 技能/领域词；term 其他词
    pub kind: String,
    pub count: u32,
    pub matched: bool,
    pub matched_in: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HardConstraint {
    pub label: String,
    pub required: String,
    pub actual: String,
    pub met: bool,
}

// ───────────────────────────── 针对性简历 ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TailoredResume {
    pub basics: Basics,
    pub summary: String,
    /// llm / offline / profile
    pub summary_origin: String,
    pub work: Vec<TailoredItem>,
    pub projects: Vec<TailoredItem>,
    pub skills: Vec<TailoredSkill>,
    pub education: Vec<EducationItem>,
    pub extras: Vec<ExtraItem>,
    pub section_order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TailoredItem {
    pub id: String,
    /// work / project
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub period: String,
    pub location: String,
    pub link: String,
    /// detailed 重点详述 / normal 常规 / brief 一行带过 / omitted 省略
    pub detail: String,
    pub score: f32,
    pub relevance: f32,
    pub reason: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub bullets: Vec<TailoredBullet>,
    pub included: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TailoredBullet {
    pub id: String,
    pub text: String,
    pub source_ids: Vec<String>,
    pub source_texts: Vec<String>,
    pub matched: Vec<String>,
    pub emphasized: bool,
    /// llm 大模型改写 / source 原文
    pub origin: String,
    pub warnings: Vec<String>,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TailoredSkill {
    pub category: String,
    pub items: Vec<SkillItem>,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SkillItem {
    pub name: String,
    pub matched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Gap {
    pub requirement: String,
    pub suggestion: String,
    /// missing 经历库中没有 / weak 有但不够充分
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Stats {
    pub total_bullets: usize,
    pub budget: usize,
    pub included_items: usize,
    pub omitted_items: usize,
    pub detailed_items: usize,
    pub brief_items: usize,
    pub keywords_matched: usize,
    pub keywords_total: usize,
    pub requirements_covered: usize,
    pub requirements_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmMeta {
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub repaired: bool,
    pub rejected_bullets: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GenerateResult {
    /// llm / offline
    pub engine: String,
    pub engine_label: String,
    pub fallback_reason: Option<String>,
    pub match_score: u32,
    pub analysis: JdAnalysis,
    pub resume: TailoredResume,
    pub gaps: Vec<Gap>,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
    pub stats: Stats,
    pub llm: Option<LlmMeta>,
}
