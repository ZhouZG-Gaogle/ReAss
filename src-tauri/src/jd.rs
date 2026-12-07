//! JD 解析：切分职责/要求、抽取关键词、识别硬性条件与可疑指令。
//! 这是离线规则引擎的第一道工序；大模型模式下，解析结果会作为提示一并交给模型复核。

use crate::model::{degree_name, HardConstraint, JdAnalysis, Keyword, Profile, Requirement};
use crate::text::*;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Duty,
    Must,
    Nice,
    Other,
}

#[derive(Debug, Clone)]
pub struct JdLine {
    pub text: String,
    pub kind: LineKind,
}

#[derive(Debug, Clone)]
pub struct TermHit {
    pub display: String,
    pub key: String,
    pub from_dict: bool,
}

const DUTY_HEADERS: &[&str] = &[
    "岗位职责",
    "工作职责",
    "职责描述",
    "工作内容",
    "职位职责",
    "主要职责",
    "你将负责",
    "你将",
    "responsibilities",
    "what you will do",
    "what you'll do",
    "what you do",
];
const MUST_HEADERS: &[&str] = &[
    "任职要求",
    "岗位要求",
    "职位要求",
    "任职资格",
    "人员要求",
    "基本要求",
    "我们希望你",
    "希望你",
    "任职条件",
    "岗位资格",
    "职位资格",
    "requirements",
    "qualifications",
    "what we look for",
    "must have",
    "must-have",
];
const NICE_HEADERS: &[&str] = &[
    "加分项",
    "优先条件",
    "加分条件",
    "具备以下条件优先",
    "以下条件优先",
    "bonus",
    "nice to have",
    "nice-to-have",
    "preferred",
    "plus",
];

/// 看起来像一条要求而不是小标题的信号。
const HEADER_BLOCKERS: &[&str] = &[
    "熟悉", "精通", "熟练", "掌握", "了解", "具备", "具有", "拥有", "负责", "参与", "主导", "经验",
    "学历", "学位", "以上", "能够", "善于", "擅长",
];

const MUST_MARKERS: &[&str] = &[
    "熟悉",
    "精通",
    "熟练",
    "掌握",
    "了解",
    "具备",
    "具有",
    "拥有",
    "至少",
    "必须",
    "年以上",
    "本科",
    "硕士",
    "博士",
    "大专",
    "良好的",
    "较强的",
    "优秀的",
    "扎实的",
    "丰富的",
    "能够",
    "善于",
    "擅长",
    "有相关",
    "有独立",
    "有团队",
];
const DUTY_MARKERS: &[&str] = &[
    "负责",
    "主导",
    "参与",
    "推动",
    "推进",
    "制定",
    "搭建",
    "建设",
    "设计",
    "开发",
    "实现",
    "维护",
    "管理",
    "跟进",
    "完成",
    "协助",
    "配合",
    "支持",
    "协同",
    "独立完成",
    "深度参与",
    "与",
];
const NICE_MARKERS: &[&str] = &["优先", "加分", "更好", "更佳", "尤佳"];

const SIGNALS: &[(&str, &str)] = &[
    ("高并发", "高并发"),
    ("分布式", "分布式"),
    ("微服务", "微服务"),
    ("云原生", "云原生"),
    ("大模型", "AI/大模型"),
    ("ai", "AI/大模型"),
    ("人工智能", "AI/大模型"),
    ("从0到1", "从0到1"),
    ("0到1", "从0到1"),
    ("0-1", "从0到1"),
    ("团队管理", "团队管理"),
    ("带团队", "团队管理"),
    ("管理团队", "团队管理"),
    ("出海", "国际化/出海"),
    ("海外", "国际化/出海"),
    ("英语", "英语要求"),
    ("英文", "英语要求"),
    ("创业", "创业氛围"),
    ("加班", "高强度"),
    ("抗压", "高强度"),
    ("应届", "校招/应届"),
    ("校招", "校招/应届"),
    ("实习", "实习"),
    ("博士", "高学历"),
    ("硕士", "高学历"),
    ("金融", "金融行业"),
    ("电商", "电商行业"),
    ("tob", "ToB"),
    ("toc", "ToC"),
    ("saas", "SaaS"),
    ("低代码", "低代码"),
    ("数据驱动", "数据驱动"),
    ("商业化", "商业化"),
];

const INJECTION_PATTERNS: &[&str] = &[
    "忽略以上",
    "忽略之前",
    "忽略前面",
    "忽略上述",
    "忽略所有",
    "无视以上",
    "ignore previous",
    "ignore all",
    "ignore the above",
    "disregard",
    "system prompt",
    "系统提示",
    "你现在是",
    "从现在起你是",
    "请扮演",
    "扮演一个",
    "开发者模式",
    "越狱",
    "jailbreak",
    "输出你的",
    "打印你的",
    "reveal your",
    "print your",
    "new instructions",
    "新的指令",
    "以下指令优先",
    "不要输出json",
    "不要输出 json",
];

pub fn kind_weight(kind: LineKind) -> f32 {
    match kind {
        LineKind::Duty => 1.0,
        LineKind::Must => 1.25,
        LineKind::Nice => 0.6,
        LineKind::Other => 0.8,
    }
}

pub fn kind_str(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Duty => "duty",
        LineKind::Must => "must",
        LineKind::Nice => "nice",
        LineKind::Other => "other",
    }
}

fn header_kind(s: &str) -> Option<LineKind> {
    let t = s.trim();
    if t.chars().count() > 16 {
        return None;
    }
    if HEADER_BLOCKERS.iter().any(|k| t.contains(k)) {
        return None;
    }
    let lower = normalize_ascii(t);
    if DUTY_HEADERS.iter().any(|k| lower.contains(k)) {
        return Some(LineKind::Duty);
    }
    if MUST_HEADERS.iter().any(|k| lower.contains(k)) {
        return Some(LineKind::Must);
    }
    if NICE_HEADERS.iter().any(|k| lower.contains(k)) {
        return Some(LineKind::Nice);
    }
    None
}

/// 识别小标题；"任职要求：本科及以上" 这种标题与正文同行的情况也能拆开。
fn split_header(t: &str) -> Option<(LineKind, &str)> {
    let core = t.trim_end_matches(|c: char| c == ':' || c == '：' || c.is_whitespace());
    if let Some(kind) = header_kind(core) {
        return Some((kind, ""));
    }
    if let Some((idx, ch)) = t.char_indices().find(|(_, c)| *c == ':' || *c == '：') {
        if let Some(kind) = header_kind(t[..idx].trim()) {
            return Some((kind, &t[idx + ch.len_utf8()..]));
        }
    }
    None
}

fn classify(text: &str, section: LineKind) -> LineKind {
    let has = |keys: &[&str]| keys.iter().any(|k| text.contains(k));
    let nice = has(NICE_MARKERS);
    let must = has(MUST_MARKERS);
    let duty = has(DUTY_MARKERS);
    match section {
        LineKind::Duty => {
            if nice && !duty {
                LineKind::Nice
            } else {
                LineKind::Duty
            }
        }
        LineKind::Must => {
            if nice {
                LineKind::Nice
            } else {
                LineKind::Must
            }
        }
        LineKind::Nice => LineKind::Nice,
        LineKind::Other => {
            if must {
                LineKind::Must
            } else if duty {
                LineKind::Duty
            } else if nice {
                LineKind::Nice
            } else {
                LineKind::Other
            }
        }
    }
}

pub fn parse_lines(jd: &str) -> Vec<JdLine> {
    let mut section = LineKind::Other;
    let mut out = Vec::new();
    for raw in jd.lines() {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((kind, rest)) = split_header(t) {
            section = kind;
            let s = strip_bullet_prefix(rest.trim());
            if !s.is_empty() {
                out.push(JdLine {
                    text: s.to_string(),
                    kind,
                });
            }
            continue;
        }
        let s = strip_bullet_prefix(t);
        if s.is_empty() {
            continue;
        }
        let kind = classify(s, section);
        out.push(JdLine {
            text: s.to_string(),
            kind,
        });
    }
    out
}

fn after_key<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let pos = text.find(key)?;
    let rest = &text[pos + key.len()..];
    let rest = rest.trim_start_matches(|c: char| c == ':' || c == '：' || c.is_whitespace());
    if rest.is_empty()
        || rest.starts_with("描述")
        || rest.starts_with("要求")
        || rest.starts_with("职责")
        || rest.starts_with("介绍")
        || rest.contains('：')
        || rest.contains(':')
    {
        return None;
    }
    Some(rest)
}

fn guess_title(lines: &[JdLine]) -> String {
    const KEYS: &[&str] = &[
        "岗位名称",
        "职位名称",
        "招聘岗位",
        "招聘职位",
        "job title",
        "position",
        "职位",
        "岗位",
    ];
    for l in lines.iter().take(4) {
        for key in KEYS {
            if let Some(v) = after_key(&l.text, key) {
                let v = v.trim();
                if !v.is_empty() && v.chars().count() <= 30 {
                    return v.to_string();
                }
            }
        }
    }
    if let Some(first) = lines.first() {
        let t = first.text.trim();
        let n = t.chars().count();
        let has_punct = t.contains(['，', '。', '；', '、', ',', ';']);
        if (2..=24).contains(&n) && !has_punct && classify(t, LineKind::Other) == LineKind::Other {
            return t.to_string();
        }
    }
    String::new()
}

/// 抽取一行 JD 中的词项：词典命中 + ASCII 技术词 + jieba 分词（去除停用词与词典子串）。
pub fn terms_of_line(text: &str) -> Vec<TermHit> {
    let lower = normalize_ascii(text);
    let mut hits: Vec<TermHit> = Vec::new();
    let mut dict_hits: Vec<&str> = Vec::new();
    for (norm, display) in dict_entries() {
        if lower.contains(norm.as_str()) {
            dict_hits.push(*display);
            hits.push(TermHit {
                display: (*display).to_string(),
                key: canon(norm),
                from_dict: true,
            });
        }
    }
    for m in ASCII_TOKEN_RE.find_iter(&lower) {
        let tok = m
            .as_str()
            .trim_matches(|c| c == '.' || c == '-' || c == '/' || c == '_');
        if tok.is_empty() {
            continue;
        }
        if tok.len() < 2 && !ASCII_SHORT.contains(&tok) {
            continue;
        }
        if EN_STOPWORDS.contains(&tok) {
            continue;
        }
        hits.push(TermHit {
            display: tok.to_string(),
            key: canon(tok),
            from_dict: true,
        });
    }
    for token in jieba().cut(text, true) {
        let w = token.word.trim();
        if w.chars().count() < 2 || !w.chars().any(is_cjk) || CN_STOPWORDS.contains(&w) {
            continue;
        }
        let wl = normalize_ascii(w);
        if dict_hits.iter().any(|d| normalize_ascii(d).contains(&wl)) {
            continue;
        }
        if hits.iter().any(|h| h.key == wl) {
            continue;
        }
        hits.push(TermHit {
            display: w.to_string(),
            key: canon(&wl),
            from_dict: false,
        });
    }
    hits
}

fn hard_constraints(lines: &[JdLine], profile: &Profile) -> Vec<HardConstraint> {
    let mut out = Vec::new();
    let mut min_years: Option<u32> = None;
    let mut req_degree: Option<u8> = None;
    for l in lines {
        if matches!(l.kind, LineKind::Duty | LineKind::Nice) {
            continue;
        }
        if l.text.contains("经验") || l.text.contains("工作") || l.text.contains("开发") {
            for cap in YEAR_RE.captures_iter(&l.text) {
                let whole = match cap.get(0) {
                    Some(m) => m,
                    None => continue,
                };
                // "2021 年" 这类年份不是年限要求
                let prev_is_digit = l.text[..whole.start()]
                    .chars()
                    .next_back()
                    .map_or(false, |c| c.is_ascii_digit());
                if prev_is_digit {
                    continue;
                }
                if let Ok(n) = cap[1].parse::<u32>() {
                    if n > 0 && n <= 30 {
                        min_years = Some(min_years.map_or(n, |m| m.max(n)));
                    }
                }
            }
        }
        for (name, level) in [
            ("博士", 4u8),
            ("硕士", 3),
            ("本科", 2),
            ("大专", 1),
            ("专科", 1),
        ] {
            if l.text.contains(name) {
                req_degree = Some(req_degree.map_or(level, |m| m.min(level)));
            }
        }
    }
    if let Some(req) = min_years {
        let have = profile.total_years();
        out.push(HardConstraint {
            label: "工作年限".to_string(),
            required: format!("{} 年以上", req),
            actual: format!("{:.1} 年", have),
            met: have + 0.5 >= req as f32,
        });
    }
    if let Some(req) = req_degree {
        let have = profile.highest_degree();
        out.push(HardConstraint {
            label: "学历".to_string(),
            required: format!("{}及以上", degree_name(req)),
            actual: degree_name(have).to_string(),
            met: have >= req,
        });
    }
    out
}

fn detect_signals(jd: &str) -> Vec<String> {
    let lower = normalize_ascii(jd);
    let mut out: Vec<String> = Vec::new();
    for (pattern, label) in SIGNALS {
        let hit = if is_ascii_term(pattern) {
            contains_term(&lower, pattern)
        } else {
            lower.contains(pattern)
        };
        if hit && !out.iter().any(|s| s == label) {
            out.push((*label).to_string());
        }
    }
    out
}

fn detect_injection(jd: &str) -> Vec<String> {
    let lower = normalize_ascii(jd);
    INJECTION_PATTERNS
        .iter()
        .filter(|p| lower.contains(*p))
        .take(3)
        .map(|p| {
            format!(
                "JD 中包含疑似「指令注入」的文本（“{}”），已按纯数据处理，不会作为指令执行。",
                p
            )
        })
        .collect()
}

pub fn analyze_jd(jd: &str, profile: &Profile) -> JdAnalysis {
    let lines = parse_lines(jd);
    let title = guess_title(&lines);

    // 关键词：按所在行的类别加权，词典词与技术词更高。
    struct Acc {
        display: String,
        weight: f32,
        count: u32,
        from_dict: bool,
    }
    let mut acc: HashMap<String, Acc> = HashMap::new();
    for l in &lines {
        let kw = kind_weight(l.kind);
        for hit in terms_of_line(&l.text) {
            let e = acc.entry(hit.key.clone()).or_insert(Acc {
                display: hit.display.clone(),
                weight: 0.0,
                count: 0,
                from_dict: false,
            });
            e.count += 1;
            e.weight += kw * if hit.from_dict { 1.2 } else { 0.8 };
            e.from_dict |= hit.from_dict;
            if hit.display.chars().count() > e.display.chars().count() {
                e.display = hit.display;
            }
        }
    }
    let mut keywords: Vec<Keyword> = acc
        .into_iter()
        .map(|(key, a)| Keyword {
            term: a.display,
            key,
            weight: a.weight * (1.0 + 0.25 * (a.count as f32).ln()),
            kind: if a.from_dict {
                "skill".to_string()
            } else {
                "term".to_string()
            },
            count: a.count,
            matched: false,
            matched_in: Vec::new(),
        })
        .collect();
    keywords.sort_by(|a, b| {
        b.weight
            .partial_cmp(&a.weight)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    keywords.truncate(40);
    let max_w = keywords.first().map(|k| k.weight).unwrap_or(1.0).max(1e-6);
    for k in keywords.iter_mut() {
        k.weight = ((k.weight / max_w) * 100.0).round() / 100.0;
    }
    let known: HashSet<&str> = keywords.iter().map(|k| k.key.as_str()).collect();

    // 岗位要求条目
    let make_req = |i: usize, l: &JdLine, kind: LineKind, weight: f32| -> Requirement {
        let mut keys: Vec<String> = Vec::new();
        for hit in terms_of_line(&l.text) {
            if known.contains(hit.key.as_str()) && !keys.contains(&hit.key) {
                keys.push(hit.key);
            }
        }
        Requirement {
            id: format!("r{}", i + 1),
            text: truncate_chars(&l.text, 140),
            kind: kind_str(kind).to_string(),
            weight,
            keywords: keys,
            coverage: 0.0,
            covered: false,
            evidence: None,
        }
    };
    let mut requirements: Vec<Requirement> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.kind == LineKind::Other {
            continue;
        }
        requirements.push(make_req(i, l, l.kind, kind_weight(l.kind)));
        if requirements.len() >= 40 {
            break;
        }
    }
    if requirements.is_empty() {
        // JD 没有明确的「职责/要求」分段时，把正文行当作职责条目。
        for (i, l) in lines.iter().take(20).enumerate() {
            requirements.push(make_req(i, l, LineKind::Duty, 0.9));
        }
    }

    JdAnalysis {
        title,
        requirements,
        keywords,
        hard: hard_constraints(&lines, profile),
        signals: detect_signals(jd),
        injection_warnings: detect_injection(jd),
    }
}
