//! 防幻觉校验：把大模型输出与经历库逐条核对，只放行有出处的内容。
//!
//! 大模型的输出永远只是「建议」。这里做确定性核验：
//! 1. 范围：只接受规定 JSON 结构里的字段，其余内容全部丢弃；
//! 2. 溯源：每条要点必须引用真实存在的原始要点 ID；
//! 3. 数字：要点中出现的每个数字都必须能在来源中找到；
//! 4. 术语：出现来源中没有的技术名词时给出警告；
//! 5. 结构：公司、职位、时间等字段永远取自经历库，不由大模型提供。
//!
//! 未通过校验的要点会被丢弃；整段经历都未通过时回退到离线规则引擎的结果。

use crate::matcher::MatchOptions;
use crate::model::*;
use crate::text::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmOutput {
    #[serde(alias = "jd_title")]
    pub jd_title: Option<String>,
    pub summary: Option<String>,
    pub work: Vec<LlmItem>,
    pub projects: Vec<LlmItem>,
    #[serde(alias = "skills_order")]
    pub skills_order: Vec<String>,
    pub gaps: Vec<LlmGap>,
    pub notes: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmItem {
    pub id: String,
    pub detail: Option<String>,
    pub bullets: Vec<LlmBullet>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmBullet {
    pub text: String,
    #[serde(alias = "source_ids")]
    pub source_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmGap {
    pub requirement: String,
    pub suggestion: String,
}

pub struct MergeResult {
    pub resume: TailoredResume,
    pub gaps: Vec<Gap>,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
    pub rejected: usize,
    pub title: Option<String>,
}

/// 从模型回复中取出 JSON 对象（容忍前后的解释文字与代码块围栏）。
pub fn parse_llm_output(raw: &str) -> Result<LlmOutput, String> {
    let start = raw
        .find('{')
        .ok_or_else(|| "输出中没有找到 JSON 对象".to_string())?;
    let end = raw
        .rfind('}')
        .ok_or_else(|| "输出中没有找到 JSON 对象".to_string())?;
    if end <= start {
        return Err("输出中没有找到完整的 JSON 对象".to_string());
    }
    serde_json::from_str::<LlmOutput>(&raw[start..=end])
        .map_err(|e| format!("JSON 解析失败：{}", e))
}

struct SrcBullet<'a> {
    id: &'a str,
    text: &'a str,
}

struct SrcItem<'a> {
    id: &'a str,
    title: &'a str,
    subtitle: &'a str,
    period: String,
    summary: &'a str,
    tags: &'a [String],
    bullets: Vec<SrcBullet<'a>>,
}

fn source_items(profile: &Profile) -> Vec<SrcItem<'_>> {
    let mut out = Vec::new();
    for w in &profile.work {
        out.push(SrcItem {
            id: &w.id,
            title: &w.title,
            subtitle: &w.company,
            period: format_period(&w.start, &w.end),
            summary: &w.summary,
            tags: &w.tags,
            bullets: w
                .bullets
                .iter()
                .map(|b| SrcBullet {
                    id: &b.id,
                    text: &b.text,
                })
                .collect(),
        });
    }
    for p in &profile.projects {
        out.push(SrcItem {
            id: &p.id,
            title: &p.name,
            subtitle: &p.role,
            period: format_period(&p.start, &p.end),
            summary: &p.summary,
            tags: &p.tags,
            bullets: p
                .bullets
                .iter()
                .map(|b| SrcBullet {
                    id: &b.id,
                    text: &b.text,
                })
                .collect(),
        });
    }
    out
}

struct Guard<'a> {
    analysis: &'a JdAnalysis,
    global_allowed: String,
    warnings: Vec<String>,
    rejected: usize,
}

impl<'a> Guard<'a> {
    fn warn(&mut self, msg: String) {
        if self.warnings.len() < 20 {
            self.warnings.push(msg);
        }
    }

    fn matched(&self, text: &str) -> Vec<String> {
        let lower = normalize_ascii(text);
        self.analysis
            .keywords
            .iter()
            .filter(|k| forms_for(&k.key).iter().any(|f| contains_term(&lower, f)))
            .map(|k| k.term.clone())
            .collect()
    }

    /// 校验并合并一段经历。返回 None 表示没有任何要点通过校验。
    fn apply_item(
        &mut self,
        off: &TailoredItem,
        src: &SrcItem,
        li: &LlmItem,
    ) -> Option<TailoredItem> {
        let detail = match li.detail.as_deref() {
            Some("detailed") => "detailed",
            Some("normal") => "normal",
            Some("brief") => "brief",
            _ => "",
        };
        let cap = match detail {
            "detailed" => 5,
            "normal" => 3,
            "brief" => 1,
            _ => 5,
        };
        let mut bullets: Vec<TailoredBullet> = Vec::new();
        for lb in &li.bullets {
            if bullets.len() >= cap {
                break;
            }
            let text = lb.text.trim();
            if text.is_empty() {
                continue;
            }
            let short = truncate_chars(text, 24);
            let found: Vec<&SrcBullet> = lb
                .source_ids
                .iter()
                .filter_map(|id| src.bullets.iter().find(|b| b.id == id.as_str()))
                .collect();
            if found.is_empty() || found.len() != lb.source_ids.len() {
                self.rejected += 1;
                self.warn(format!(
                    "{}：要点「{}」引用了不存在的原始要点 ID，已丢弃",
                    src.id, short
                ));
                continue;
            }
            if text.chars().count() > 140 {
                self.rejected += 1;
                self.warn(format!("{}：要点「{}」过长，已丢弃", src.id, short));
                continue;
            }
            let mut allowed: Vec<&str> = found.iter().map(|b| b.text).collect();
            allowed.push(src.summary);
            allowed.push(src.period.as_str());
            allowed.push(src.title);
            allowed.push(src.subtitle);
            for t in src.tags {
                allowed.push(t.as_str());
            }
            if let Some(num) = first_unbacked_number(text, &allowed) {
                self.rejected += 1;
                self.warn(format!(
                    "{}：要点「{}」中的数字 {} 在原始经历中没有出处，已丢弃",
                    src.id, short, num
                ));
                continue;
            }
            let mut notes: Vec<String> = Vec::new();
            let allowed_terms =
                normalize_ascii(&format!("{} {}", allowed.join(" "), self.global_allowed));
            let new_terms: Vec<String> = ascii_tokens(text)
                .into_iter()
                .filter(|t| !contains_term(&allowed_terms, t))
                .collect();
            if !new_terms.is_empty() {
                notes.push(format!(
                    "出现了原始经历中没有的术语：{}",
                    new_terms.join("、")
                ));
            }
            if bigram_overlap(text, &allowed) < 0.3 {
                notes.push("措辞与原文差异较大，请核对是否偏离事实".to_string());
            }
            let matched = self.matched(text);
            bullets.push(TailoredBullet {
                id: format!("{}#llm{}", src.id, bullets.len() + 1),
                text: text.to_string(),
                source_ids: found.iter().map(|b| b.id.to_string()).collect(),
                source_texts: found.iter().map(|b| b.text.to_string()).collect(),
                matched,
                emphasized: true,
                origin: "llm".to_string(),
                warnings: notes,
                score: 1.0,
            });
        }
        if bullets.is_empty() {
            return None;
        }
        let detail = if detail.is_empty() {
            if bullets.len() >= 4 {
                "detailed"
            } else if bullets.len() >= 2 {
                "normal"
            } else {
                "brief"
            }
        } else {
            detail
        };
        let mut item = off.clone();
        item.detail = detail.to_string();
        item.included = true;
        item.reason = format!("大模型改写，{} 条要点通过校验", bullets.len());
        item.bullets = bullets;
        Some(item)
    }
}

fn merge_work(
    offline_items: &[TailoredItem],
    llm_items: &[LlmItem],
    by_id: &HashMap<&str, &SrcItem>,
    g: &mut Guard,
) -> Vec<TailoredItem> {
    let llm_map: HashMap<&str, &LlmItem> = llm_items.iter().map(|i| (i.id.as_str(), i)).collect();
    for li in llm_items {
        if !by_id.contains_key(li.id.as_str()) {
            g.warn(format!(
                "大模型返回了不存在的经历 ID：{}，已忽略",
                truncate_chars(&li.id, 20)
            ));
        }
    }
    let mut out = Vec::new();
    for off in offline_items {
        match (llm_map.get(off.id.as_str()), by_id.get(off.id.as_str())) {
            (Some(li), Some(src)) => {
                let merged = if li.bullets.is_empty() {
                    None
                } else {
                    g.apply_item(off, src, li)
                };
                match merged {
                    Some(item) => out.push(item),
                    None => {
                        if !li.bullets.is_empty() {
                            g.warn(format!("{}：没有要点通过校验，已回退为离线版本", off.id));
                        }
                        out.push(off.clone());
                    }
                }
            }
            _ => out.push(off.clone()),
        }
    }
    out
}

fn merge_projects(
    offline_items: &[TailoredItem],
    llm_items: &[LlmItem],
    by_id: &HashMap<&str, &SrcItem>,
    g: &mut Guard,
) -> Vec<TailoredItem> {
    let off_map: HashMap<&str, &TailoredItem> =
        offline_items.iter().map(|i| (i.id.as_str(), i)).collect();
    let mut out = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for li in llm_items {
        if !seen.insert(li.id.as_str()) {
            continue;
        }
        match (off_map.get(li.id.as_str()), by_id.get(li.id.as_str())) {
            (Some(off), Some(src)) => {
                if li.bullets.is_empty() {
                    continue;
                }
                match g.apply_item(off, src, li) {
                    Some(item) => out.push(item),
                    None => g.warn(format!("{}：没有要点通过校验，已省略", off.id)),
                }
            }
            _ => g.warn(format!(
                "大模型返回了不存在的项目 ID：{}，已忽略",
                truncate_chars(&li.id, 20)
            )),
        }
    }
    if out.is_empty() {
        return offline_items.to_vec();
    }
    out
}

/// 总量超出预算时，从简述、常规的经历开始削减，每段至少保留一条。
fn trim_to_budget(work: &mut [TailoredItem], projects: &mut [TailoredItem], mut excess: usize) {
    for level in ["brief", "normal", "detailed"] {
        for list in [work.iter_mut(), projects.iter_mut()] {
            for it in list.filter(|i| i.detail == level) {
                while excess > 0 && it.bullets.len() > 1 {
                    it.bullets.pop();
                    excess -= 1;
                }
            }
        }
        if excess == 0 {
            break;
        }
    }
}

pub fn merge(
    profile: &Profile,
    analysis: &JdAnalysis,
    offline: &TailoredResume,
    out: &LlmOutput,
    opts: &MatchOptions,
) -> MergeResult {
    let sources = source_items(profile);
    let by_id: HashMap<&str, &SrcItem> = sources.iter().map(|s| (s.id, s)).collect();
    let profile_text = profile.full_text();
    let global_allowed = format!(
        "{} {}",
        profile_text,
        profile
            .skills
            .iter()
            .flat_map(|g| g.items.iter().map(|s| s.as_str()))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut g = Guard {
        analysis,
        global_allowed,
        warnings: Vec::new(),
        rejected: 0,
    };
    let mut resume = offline.clone();

    // 个人总结：长度与数字都要核验。
    if let Some(s) = out
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let n = s.chars().count();
        if !(10..=200).contains(&n) {
            g.warn("个人总结长度超出范围，已改用离线版本".to_string());
        } else if let Some(num) = first_unbacked_number(s, &[profile_text.as_str()]) {
            g.warn(format!(
                "个人总结中的数字「{}」在经历库中没有出处，已改用离线版本",
                num
            ));
        } else {
            resume.summary = s.to_string();
            resume.summary_origin = "llm".to_string();
        }
    }

    resume.work = merge_work(&offline.work, &out.work, &by_id, &mut g);
    resume.projects = merge_projects(&offline.projects, &out.projects, &by_id, &mut g);

    let total: usize = resume
        .work
        .iter()
        .chain(resume.projects.iter())
        .map(|i| i.bullets.len())
        .sum();
    let cap = opts.budget + 4;
    if total > cap {
        trim_to_budget(&mut resume.work, &mut resume.projects, total - cap);
    }

    if !out.skills_order.is_empty() {
        let mut order: Vec<usize> = (0..resume.skills.len()).collect();
        order.sort_by_key(|&i| {
            out.skills_order
                .iter()
                .position(|c| c == &resume.skills[i].category)
                .unwrap_or(usize::MAX)
        });
        resume.skills = order
            .into_iter()
            .map(|i| resume.skills[i].clone())
            .collect();
    }

    // 缺口：以大模型的判断为主，补充离线引擎发现但大模型没提到的。
    let mut gaps: Vec<Gap> = out
        .gaps
        .iter()
        .filter(|x| !x.requirement.trim().is_empty())
        .take(6)
        .map(|x| Gap {
            requirement: truncate_chars(&x.requirement, 120),
            suggestion: truncate_chars(&x.suggestion, 200),
            kind: "llm".to_string(),
        })
        .collect();
    for og in offline_gaps(analysis) {
        if gaps.len() >= 10 {
            break;
        }
        let mentioned = gaps.iter().any(|x| {
            x.requirement.contains(&og.requirement) || og.requirement.contains(&x.requirement)
        });
        if !mentioned {
            gaps.push(og);
        }
    }

    let mut notes: Vec<String> = out
        .notes
        .iter()
        .map(|n| truncate_chars(n, 80))
        .filter(|n| !n.is_empty())
        .take(6)
        .collect();
    if notes.is_empty() {
        notes = offline_notes();
    }

    let title = out
        .jd_title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| truncate_chars(t, 40));

    MergeResult {
        resume,
        gaps,
        notes,
        warnings: g.warnings,
        rejected: g.rejected,
        title,
    }
}

/// 按「未覆盖的要求」生成一份精简的离线缺口列表。
fn offline_gaps(analysis: &JdAnalysis) -> Vec<Gap> {
    analysis
        .requirements
        .iter()
        .filter(|r| !r.covered)
        .take(8)
        .map(|r| Gap {
            requirement: r.text.clone(),
            suggestion: "经历库中未找到直接对应的经历。若确有相关经验，请先补充到经历库；没有经历支撑的内容不要写入简历。"
                .to_string(),
            kind: "missing".to_string(),
        })
        .collect()
}

fn offline_notes() -> Vec<String> {
    vec!["已通过离线规则引擎生成；配置大模型订阅后可获得更贴合 JD 的改写。".to_string()]
}
