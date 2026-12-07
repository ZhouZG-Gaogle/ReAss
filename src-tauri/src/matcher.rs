//! 离线规则引擎：关键词加权匹配 → 相关度评分 → 按相关度分配要点预算（决定详略）→ 生成针对性简历。
//!
//! 核心思路是「要点预算」：给定一份简历能容纳的要点总数，把它们优先分给与 JD 最相关的经历，
//! 相关度低的经历只保留一行。这样既避免流水账，也避免平均用力导致重点不突出。

use crate::model::*;
use crate::text::*;
use std::cmp::Ordering;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct MatchOptions {
    /// 全文要点预算（工作经历 + 项目经历）。
    pub budget: usize,
    /// 保留全部工作经历（不相关的压缩为一行），避免履历出现空档。
    pub keep_all_work: bool,
    pub max_projects: usize,
    /// 教育背景排在工作经历之前。
    pub education_first: bool,
    /// 输出「个人总结」章节。
    pub show_summary: bool,
    pub force_include: Vec<String>,
    pub force_exclude: Vec<String>,
}

pub struct OfflineOutput {
    pub resume: TailoredResume,
    pub gaps: Vec<Gap>,
    pub notes: Vec<String>,
    pub stats: Stats,
    pub match_score: u32,
}

pub(crate) struct BulletCtx {
    pub id: String,
    pub text: String,
    pub lower: String,
    pub has_number: bool,
    pub score: f32,
    pub rel: f32,
    pub matched: Vec<String>,
}

pub(crate) struct ItemCtx {
    pub id: String,
    pub kind: &'static str,
    pub title: String,
    pub subtitle: String,
    pub period: String,
    pub location: String,
    pub link: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub bullets: Vec<BulletCtx>,
    pub context_lower: String,
    pub full_lower: String,
    pub start: Option<(i32, u32)>,
    pub recency: f32,
    pub score: f32,
    pub rel: f32,
    pub cap: usize,
    pub allocated: usize,
    pub order: Vec<usize>,
    pub included: bool,
    pub forced: bool,
    pub reason: String,
    /// detailed / normal / brief / omitted，由预算分配结果决定。
    pub detail: String,
}

impl ItemCtx {
    pub fn display_title(&self) -> String {
        if self.kind == "work" {
            format!("{} · {}", self.subtitle, self.title)
        } else {
            self.title.clone()
        }
    }
}

pub(crate) struct Term {
    pub key: String,
    pub weight: f32,
    pub forms: Vec<String>,
}

fn round2(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}

pub(crate) fn build_contexts(profile: &Profile) -> (Vec<ItemCtx>, Vec<ItemCtx>) {
    let mut work: Vec<ItemCtx> = profile
        .work
        .iter()
        .map(|w| {
            let context = format!(
                "{} {} {} {} {}",
                w.title,
                w.company,
                w.department,
                w.summary,
                w.tags.join(" ")
            );
            let bullets: Vec<BulletCtx> = w
                .bullets
                .iter()
                .map(|b| {
                    let joined = format!("{} {}", b.text, b.tags.join(" "));
                    BulletCtx {
                        id: b.id.clone(),
                        text: b.text.clone(),
                        lower: normalize_ascii(&joined),
                        has_number: !number_tokens(&b.text).is_empty(),
                        score: 0.0,
                        rel: 0.0,
                        matched: Vec::new(),
                    }
                })
                .collect();
            let full = format!(
                "{} {}",
                context,
                w.bullets
                    .iter()
                    .map(|b| format!("{} {}", b.text, b.tags.join(" ")))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            ItemCtx {
                id: w.id.clone(),
                kind: "work",
                title: w.title.clone(),
                subtitle: w.company.clone(),
                period: format_period(&w.start, &w.end),
                location: w.location.clone(),
                link: String::new(),
                summary: w.summary.clone(),
                tags: w.tags.clone(),
                bullets,
                context_lower: normalize_ascii(&context),
                full_lower: normalize_ascii(&full),
                start: parse_ym(&w.start, 1),
                recency: 1.0,
                score: 0.0,
                rel: 0.0,
                cap: 0,
                allocated: 0,
                order: Vec::new(),
                included: false,
                forced: false,
                reason: String::new(),
                detail: "omitted".to_string(),
            }
        })
        .collect();
    // 最近的经历在前，并给予轻微的时间权重。
    work.sort_by(|a, b| b.start.cmp(&a.start));
    let n = work.len();
    for (i, w) in work.iter_mut().enumerate() {
        w.recency = if n <= 1 {
            1.1
        } else {
            1.15 - 0.25 * (i as f32) / ((n - 1) as f32)
        };
    }

    let projects: Vec<ItemCtx> = profile
        .projects
        .iter()
        .map(|p| {
            let context = format!(
                "{} {} {} {} {}",
                p.name,
                p.role,
                p.organization,
                p.summary,
                p.tags.join(" ")
            );
            let bullets: Vec<BulletCtx> = p
                .bullets
                .iter()
                .map(|b| {
                    let joined = format!("{} {}", b.text, b.tags.join(" "));
                    BulletCtx {
                        id: b.id.clone(),
                        text: b.text.clone(),
                        lower: normalize_ascii(&joined),
                        has_number: !number_tokens(&b.text).is_empty(),
                        score: 0.0,
                        rel: 0.0,
                        matched: Vec::new(),
                    }
                })
                .collect();
            let full = format!(
                "{} {}",
                context,
                p.bullets
                    .iter()
                    .map(|b| format!("{} {}", b.text, b.tags.join(" ")))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let subtitle = match (p.role.trim().is_empty(), p.organization.trim().is_empty()) {
                (false, false) => format!("{} · {}", p.role, p.organization),
                (false, true) => p.role.clone(),
                (true, false) => p.organization.clone(),
                (true, true) => String::new(),
            };
            ItemCtx {
                id: p.id.clone(),
                kind: "project",
                title: p.name.clone(),
                subtitle,
                period: format_period(&p.start, &p.end),
                location: String::new(),
                link: p.link.clone(),
                summary: p.summary.clone(),
                tags: p.tags.clone(),
                bullets,
                context_lower: normalize_ascii(&context),
                full_lower: normalize_ascii(&full),
                start: parse_ym(&p.start, 1),
                recency: 1.0,
                score: 0.0,
                rel: 0.0,
                cap: 0,
                allocated: 0,
                order: Vec::new(),
                included: false,
                forced: false,
                reason: String::new(),
                detail: "omitted".to_string(),
            }
        })
        .collect();

    (work, projects)
}

fn reason_for(rel: f32) -> &'static str {
    if rel >= 0.6 {
        "与岗位高度相关，重点展开"
    } else if rel >= 0.3 {
        "与岗位相关，常规展开"
    } else if rel >= 0.15 {
        "与岗位部分相关，简要展开"
    } else {
        "与岗位相关度低，仅保留一行"
    }
}

struct Slot {
    work: bool,
    idx: usize,
}

fn item<'a>(work: &'a [ItemCtx], projects: &'a [ItemCtx], s: &Slot) -> &'a ItemCtx {
    if s.work {
        &work[s.idx]
    } else {
        &projects[s.idx]
    }
}

fn item_mut<'a>(work: &'a mut [ItemCtx], projects: &'a mut [ItemCtx], s: &Slot) -> &'a mut ItemCtx {
    if s.work {
        &mut work[s.idx]
    } else {
        &mut projects[s.idx]
    }
}

fn to_tailored(it: &ItemCtx, analysis: &JdAnalysis) -> TailoredItem {
    let mut bullets = Vec::new();
    for (rank, &bi) in it.order.iter().take(it.allocated).enumerate() {
        let b = &it.bullets[bi];
        let matched: Vec<String> = b
            .matched
            .iter()
            .filter_map(|k| {
                analysis
                    .keywords
                    .iter()
                    .find(|kw| &kw.key == k)
                    .map(|kw| kw.term.clone())
            })
            .collect();
        bullets.push(TailoredBullet {
            id: format!("{}#{}", it.id, rank + 1),
            text: b.text.clone(),
            source_ids: vec![b.id.clone()],
            source_texts: vec![b.text.clone()],
            matched,
            emphasized: b.rel >= 0.35,
            origin: "source".to_string(),
            warnings: Vec::new(),
            score: round2(b.rel),
        });
    }
    TailoredItem {
        id: it.id.clone(),
        kind: it.kind.to_string(),
        title: it.title.clone(),
        subtitle: it.subtitle.clone(),
        period: it.period.clone(),
        location: it.location.clone(),
        link: it.link.clone(),
        detail: it.detail.clone(),
        score: round2(it.score),
        relevance: round2(it.rel),
        reason: it.reason.clone(),
        summary: it.summary.clone(),
        tags: it.tags.clone(),
        bullets,
        included: it.included,
    }
}

fn offline_summary(profile: &Profile, analysis: &JdAnalysis, work: &[ItemCtx]) -> String {
    let years = profile.total_years();
    let headline = profile.basics.headline.trim();
    let mut parts: Vec<String> = Vec::new();
    if !headline.is_empty() {
        parts.push(headline.to_string());
    } else if years >= 0.5 {
        parts.push(format!("{:.0} 年工作经验", years.round()));
    }
    let strengths: Vec<String> = analysis
        .keywords
        .iter()
        .filter(|k| k.matched && k.kind == "skill")
        .take(5)
        .map(|k| k.term.clone())
        .collect();
    if !strengths.is_empty() {
        parts.push(format!("擅长 {}", strengths.join("、")));
    }
    if let Some(top) = work
        .iter()
        .filter(|w| w.included)
        .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(Ordering::Equal))
    {
        let mut clause = format!("曾任 {} {}", top.subtitle, top.title);
        if let Some(&bi) = top.order.first() {
            let t = first_clause(&top.bullets[bi].text, 14, 40);
            if !t.is_empty() {
                clause.push('，');
                clause.push_str(&t);
            }
        }
        parts.push(clause);
    }
    let mut s = parts.join("；");
    if !s.is_empty() {
        s.push('。');
    }
    s
}

pub fn build(profile: &Profile, analysis: &mut JdAnalysis, opts: &MatchOptions) -> OfflineOutput {
    let (mut work, mut projects) = build_contexts(profile);
    let terms: Vec<Term> = analysis
        .keywords
        .iter()
        .map(|k| Term {
            key: k.key.clone(),
            weight: k.weight,
            forms: forms_for(&k.key),
        })
        .collect();

    // 技能、教育、证书虽然不属于经历条目，但同样是岗位要求的证据来源。
    let globals: Vec<(&'static str, String)> = vec![
        (
            "专业技能",
            normalize_ascii(
                &profile
                    .skills
                    .iter()
                    .map(|g| format!("{} {}", g.category, g.items.join(" ")))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        ),
        (
            "教育背景",
            normalize_ascii(
                &profile
                    .education
                    .iter()
                    .map(|e| format!("{} {} {} {}", e.school, e.degree, e.major, e.honors))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        ),
        (
            "职称技能",
            normalize_ascii(
                &profile
                    .extras
                    .iter()
                    .map(|x| format!("{} {} {}", x.title, x.category, x.detail))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        ),
    ];

    // ── 评分：词项权重 × IDF × 词频饱和 × 时间权重 ──
    {
        let mut items: Vec<&mut ItemCtx> = work.iter_mut().chain(projects.iter_mut()).collect();
        let n_items = items.len().max(1) as f32;
        let mut idf = vec![1.0f32; terms.len()];
        for (ti, t) in terms.iter().enumerate() {
            let df = items
                .iter()
                .filter(|it| t.forms.iter().any(|f| contains_term(&it.full_lower, f)))
                .count() as f32;
            idf[ti] = ((n_items + 1.0) / (df + 1.0)).ln() + 1.0;
        }
        for it in items.iter_mut() {
            let mut s = 0.0f32;
            for (ti, t) in terms.iter().enumerate() {
                let mut tf = 0.0f32;
                for f in &t.forms {
                    tf += 2.0 * count_term(&it.context_lower, f) as f32;
                    for b in &it.bullets {
                        tf += count_term(&b.lower, f) as f32;
                    }
                }
                if tf > 0.0 {
                    s += t.weight * idf[ti] * (tf / (tf + 1.5));
                }
            }
            it.score = s * it.recency;
        }
        let mut max_b = 0.0f32;
        for it in items.iter_mut() {
            for b in it.bullets.iter_mut() {
                let mut s = 0.0f32;
                let mut matched = Vec::new();
                for (ti, t) in terms.iter().enumerate() {
                    if t.forms.iter().any(|f| contains_term(&b.lower, f)) {
                        s += t.weight * idf[ti];
                        matched.push(t.key.clone());
                    }
                }
                b.score = s;
                b.matched = matched;
                if s > max_b {
                    max_b = s;
                }
            }
        }
        for it in items.iter_mut() {
            for b in it.bullets.iter_mut() {
                let base = if max_b > 0.0 { b.score / max_b } else { 0.0 };
                b.rel = (base * 0.9 + if b.has_number { 0.1 } else { 0.0 }).min(1.0);
            }
            let mut order: Vec<usize> = (0..it.bullets.len()).collect();
            // 稳定排序：相关度高的在前，其次是带数字的，其余保持原有顺序。
            order.sort_by(|a, b| {
                let x = it.bullets[*a].rel;
                let y = it.bullets[*b].rel;
                y.partial_cmp(&x).unwrap_or(Ordering::Equal)
            });
            it.order = order;
        }

        // ── 每条岗位要求的覆盖度与证据 ──
        for r in analysis.requirements.iter_mut() {
            let keys: Vec<usize> = terms
                .iter()
                .enumerate()
                .filter(|(_, t)| r.keywords.iter().any(|k| k == &t.key))
                .map(|(i, _)| i)
                .collect();
            if keys.is_empty() {
                continue;
            }
            let denom: f32 = keys.iter().map(|&i| terms[i].weight).sum::<f32>().max(1e-6);
            let mut best = 0.0f32;
            let mut evidence: Option<Evidence> = None;
            for it in items.iter() {
                let c = keys
                    .iter()
                    .filter(|&&i| {
                        terms[i]
                            .forms
                            .iter()
                            .any(|f| contains_term(&it.context_lower, f))
                    })
                    .map(|&i| terms[i].weight)
                    .sum::<f32>()
                    / denom;
                if c > best {
                    best = c;
                    evidence = Some(Evidence {
                        item_id: it.id.clone(),
                        item_title: it.display_title(),
                        bullet_id: String::new(),
                        snippet: truncate_chars(&it.summary, 60),
                    });
                }
                for b in &it.bullets {
                    let c = keys
                        .iter()
                        .filter(|&&i| terms[i].forms.iter().any(|f| contains_term(&b.lower, f)))
                        .map(|&i| terms[i].weight)
                        .sum::<f32>()
                        / denom;
                    if c > best {
                        best = c;
                        evidence = Some(Evidence {
                            item_id: it.id.clone(),
                            item_title: it.display_title(),
                            bullet_id: b.id.clone(),
                            snippet: truncate_chars(&b.text, 60),
                        });
                    }
                }
            }
            for (label, text) in &globals {
                let c = keys
                    .iter()
                    .filter(|&&i| terms[i].forms.iter().any(|f| contains_term(text, f)))
                    .map(|&i| terms[i].weight)
                    .sum::<f32>()
                    / denom;
                if c > best {
                    best = c;
                    evidence = Some(Evidence {
                        item_id: String::new(),
                        item_title: (*label).to_string(),
                        bullet_id: String::new(),
                        snippet: String::new(),
                    });
                }
            }
            r.coverage = round2(best);
            r.covered = best >= 0.5;
            r.evidence = evidence;
        }
    }

    for (ti, t) in terms.iter().enumerate() {
        let mut hit: Vec<String> = work
            .iter()
            .chain(projects.iter())
            .filter(|it| t.forms.iter().any(|f| contains_term(&it.full_lower, f)))
            .map(|it| it.display_title())
            .take(3)
            .collect();
        for (label, text) in &globals {
            if hit.len() < 3 && t.forms.iter().any(|f| contains_term(text, f)) {
                hit.push((*label).to_string());
            }
        }
        if let Some(k) = analysis.keywords.get_mut(ti) {
            k.matched = !hit.is_empty();
            k.matched_in = hit;
        }
    }

    // ── 入选与详略 ──
    let force_in: HashSet<&str> = opts.force_include.iter().map(|s| s.as_str()).collect();
    let force_out: HashSet<&str> = opts.force_exclude.iter().map(|s| s.as_str()).collect();

    let max_w = work.iter().map(|i| i.score).fold(0.0f32, f32::max);
    for w in work.iter_mut() {
        w.rel = if max_w > 0.0 { w.score / max_w } else { 0.0 };
    }
    let max_p = projects.iter().map(|i| i.score).fold(0.0f32, f32::max);
    for p in projects.iter_mut() {
        p.rel = if max_p > 0.0 { p.score / max_p } else { 0.0 };
    }

    for (i, w) in work.iter_mut().enumerate() {
        if force_out.contains(w.id.as_str()) {
            w.included = false;
            w.reason = "已手动排除".to_string();
        } else if force_in.contains(w.id.as_str()) {
            w.included = true;
            w.forced = true;
            w.reason = "已手动加入".to_string();
        } else if opts.keep_all_work || w.rel >= 0.2 || i == 0 {
            w.included = true;
            w.reason = reason_for(w.rel).to_string();
        } else {
            w.included = false;
            w.reason = "与岗位相关度低，且当前设置为只保留相关经历".to_string();
        }
    }
    for (i, w) in work.iter_mut().enumerate() {
        let n = w.bullets.len();
        w.cap = if !w.included {
            0
        } else if w.forced {
            5.min(n)
        } else if w.rel < 0.15 {
            // 完全没有命中任何关键词时，至少让最近的一段经历正常展开。
            if max_w <= 0.0 && i == 0 {
                3.min(n)
            } else {
                1.min(n)
            }
        } else {
            5.min(n)
        };
    }

    let mut p_order: Vec<usize> = (0..projects.len()).collect();
    p_order.sort_by(|a, b| {
        projects[*b]
            .score
            .partial_cmp(&projects[*a].score)
            .unwrap_or(Ordering::Equal)
    });
    let mut kept = 0usize;
    for &i in &p_order {
        let p = &mut projects[i];
        if force_out.contains(p.id.as_str()) {
            p.included = false;
            p.reason = "已手动排除".to_string();
        } else if force_in.contains(p.id.as_str()) {
            p.included = true;
            p.forced = true;
            p.reason = "已手动加入".to_string();
            kept += 1;
        } else if kept < opts.max_projects && p.rel >= 0.35 {
            p.included = true;
            p.reason = reason_for(p.rel).to_string();
            kept += 1;
        } else {
            p.included = false;
            p.reason = if p.rel < 0.35 {
                "与岗位相关度低，已省略".to_string()
            } else {
                "相关项目较多，仅保留最相关的几个".to_string()
            };
        }
    }
    for p in projects.iter_mut() {
        let n = p.bullets.len();
        p.cap = if !p.included {
            0
        } else if p.forced || p.rel >= 0.15 {
            5.min(n)
        } else {
            1.min(n)
        };
    }

    // ── 预算分配：先每段经历 1 条，再把剩余预算逐条分给「相关度 × 下一条要点价值」最高者 ──
    let mut slots: Vec<Slot> = work
        .iter()
        .enumerate()
        .filter(|(_, w)| w.included && !w.bullets.is_empty())
        .map(|(i, _)| Slot { work: true, idx: i })
        .chain(
            projects
                .iter()
                .enumerate()
                .filter(|(_, p)| p.included && !p.bullets.is_empty())
                .map(|(i, _)| Slot {
                    work: false,
                    idx: i,
                }),
        )
        .collect();
    slots.sort_by(|a, b| {
        let x = item(&work, &projects, b);
        let y = item(&work, &projects, a);
        x.rel.partial_cmp(&y.rel).unwrap_or(Ordering::Equal)
    });
    let mut used = 0usize;
    for s in &slots {
        if used >= opts.budget {
            break;
        }
        let it = item_mut(&mut work, &mut projects, s);
        if it.cap >= 1 {
            it.allocated = 1;
            used += 1;
        }
    }
    while used < opts.budget {
        let mut best: Option<(usize, f32)> = None;
        for (si, s) in slots.iter().enumerate() {
            let it = item(&work, &projects, s);
            if it.allocated >= it.cap {
                continue;
            }
            let next = it.bullets[it.order[it.allocated]].rel;
            let prio = it.rel * (0.6 + next) + if it.forced { 1.0 } else { 0.0 };
            if best.map_or(true, |(_, p)| prio > p) {
                best = Some((si, prio));
            }
        }
        match best {
            Some((si, _)) => {
                item_mut(&mut work, &mut projects, &slots[si]).allocated += 1;
                used += 1;
            }
            None => break,
        }
    }
    for it in work.iter_mut().chain(projects.iter_mut()) {
        it.detail = if !it.included {
            "omitted".to_string()
        } else if it.allocated >= 4 {
            "detailed".to_string()
        } else if it.allocated >= 2 {
            "normal".to_string()
        } else {
            "brief".to_string()
        };
    }

    // ── 技能：按命中词项重排分类与条目 ──
    let mut skills: Vec<TailoredSkill> = profile
        .skills
        .iter()
        .map(|g| {
            let mut score = 0.0f32;
            let mut items: Vec<SkillItem> = g
                .items
                .iter()
                .map(|s| {
                    let lower = normalize_ascii(s);
                    let mut matched = false;
                    for t in &terms {
                        if t.forms.iter().any(|f| contains_term(&lower, f)) {
                            matched = true;
                            score += t.weight;
                        }
                    }
                    SkillItem {
                        name: s.clone(),
                        matched,
                    }
                })
                .collect();
            items.sort_by(|a, b| b.matched.cmp(&a.matched));
            TailoredSkill {
                category: g.category.clone(),
                items,
                score,
            }
        })
        .collect();
    skills.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));

    // ── 缺口与建议 ──
    let mut gaps: Vec<Gap> = Vec::new();
    for r in &analysis.requirements {
        // 加分项未覆盖不算缺口；没有关键词的要求无法判断，也跳过。
        if r.covered || r.kind == "nice" || r.keywords.is_empty() {
            continue;
        }
        // 只列出技能/领域词的缺口，避免「治理」「拆分」这类泛词干扰。
        let missing: Vec<String> = r
            .keywords
            .iter()
            .filter_map(|k| analysis.keywords.iter().find(|kw| &kw.key == k))
            .filter(|kw| kw.kind == "skill" && !kw.matched)
            .map(|kw| kw.term.clone())
            .collect();
        let (kind, suggestion) = if missing.is_empty() {
            (
                "weak",
                "经历库中有相关经历，但未集中体现；建议在对应经历下补充具体做法与量化结果。"
                    .to_string(),
            )
        } else {
            (
                "missing",
                format!(
                    "经历库中未找到「{}」的直接经历。若确有相关经验，请先补充到经历库；没有经历支撑的内容不要写入简历。",
                    missing.join("、")
                ),
            )
        };
        gaps.push(Gap {
            requirement: r.text.clone(),
            suggestion,
            kind: kind.to_string(),
        });
        if gaps.len() >= 8 {
            break;
        }
    }

    let mut notes: Vec<String> = Vec::new();
    let omitted_projects = projects.iter().filter(|p| !p.included).count();
    if omitted_projects > 0 {
        notes.push(format!(
            "已省略 {} 个与岗位相关度较低的项目",
            omitted_projects
        ));
    }
    let brief_work: Vec<&str> = work
        .iter()
        .filter(|w| w.included && w.detail == "brief")
        .map(|w| w.subtitle.as_str())
        .collect();
    if !brief_work.is_empty() {
        notes.push(format!(
            "「{}」与岗位相关度较低，已压缩为一行",
            brief_work.join("」「")
        ));
    }
    if !work.iter().any(|w| w.detail == "detailed")
        && !projects.iter().any(|p| p.detail == "detailed")
    {
        notes
            .push("没有找到与 JD 高度相关的经历，建议补充更贴合的经历，或调整目标岗位".to_string());
    }
    let weak: Vec<String> = work
        .iter()
        .chain(projects.iter())
        .filter(|i| i.detail == "detailed")
        .filter(|i| {
            let no_num = i.bullets.iter().filter(|b| !b.has_number).count();
            no_num * 2 >= i.bullets.len().max(1)
        })
        .map(|i| i.display_title())
        .take(2)
        .collect();
    if !weak.is_empty() {
        notes.push(format!(
            "「{}」的重点要点缺少量化结果，建议补充数字（规模、比例、耗时等）",
            weak.join("」「")
        ));
    }

    // ── 匹配度：岗位要求覆盖 70% + 关键词覆盖 30%，硬性条件不满足扣分 ──
    let req_cov = if analysis.requirements.is_empty() {
        0.0
    } else {
        analysis
            .requirements
            .iter()
            .map(|r| r.weight * r.coverage)
            .sum::<f32>()
            / analysis
                .requirements
                .iter()
                .map(|r| r.weight)
                .sum::<f32>()
                .max(1e-6)
    };
    let kw_total: f32 = analysis.keywords.iter().map(|k| k.weight).sum();
    let kw_cov = if kw_total > 0.0 {
        analysis
            .keywords
            .iter()
            .filter(|k| k.matched)
            .map(|k| k.weight)
            .sum::<f32>()
            / kw_total
    } else {
        0.0
    };
    let mut score = 100.0 * (0.7 * req_cov + 0.3 * kw_cov);
    for h in &analysis.hard {
        if !h.met {
            score -= 8.0;
        }
    }
    let match_score = score.clamp(0.0, 100.0).round() as u32;

    let all: Vec<&ItemCtx> = work.iter().chain(projects.iter()).collect();
    let stats = Stats {
        total_bullets: all.iter().map(|i| i.allocated).sum(),
        budget: opts.budget,
        included_items: all.iter().filter(|i| i.included).count(),
        omitted_items: all.iter().filter(|i| !i.included).count(),
        detailed_items: all.iter().filter(|i| i.detail == "detailed").count(),
        brief_items: all
            .iter()
            .filter(|i| i.included && i.detail == "brief")
            .count(),
        keywords_matched: analysis.keywords.iter().filter(|k| k.matched).count(),
        keywords_total: analysis.keywords.len(),
        requirements_covered: analysis.requirements.iter().filter(|r| r.covered).count(),
        requirements_total: analysis.requirements.len(),
    };

    let campus = analysis.signals.iter().any(|s| s == "校招/应届") && profile.total_years() < 1.5;
    // 版式顺序：个人总结（可选）→ 教育背景 → 工作经历 → 项目经历 → 专业技能 → 职称技能。
    let edu_first = opts.education_first || campus;
    let mut order: Vec<&str> = Vec::new();
    if opts.show_summary {
        order.push("summary");
    }
    if edu_first {
        order.push("education");
    }
    order.extend(["work", "projects", "skills", "extras"]);
    if !edu_first {
        order.push("education");
    }
    let section_order: Vec<String> = order.iter().map(|s| (*s).to_string()).collect();

    let resume = TailoredResume {
        basics: profile.basics.clone(),
        summary: offline_summary(profile, analysis, &work),
        summary_origin: "offline".to_string(),
        work: work.iter().map(|w| to_tailored(w, analysis)).collect(),
        projects: projects.iter().map(|p| to_tailored(p, analysis)).collect(),
        skills,
        education: profile.education.clone(),
        extras: profile.extras.clone(),
        section_order,
    };

    OfflineOutput {
        resume,
        gaps,
        notes,
        stats,
        match_score,
    }
}
