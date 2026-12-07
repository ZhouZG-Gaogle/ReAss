//! 简历渲染：屏幕预览与导出共用同一份样式（前端通过 resume_css 命令取回并注入），
//! 因此预览看到的效果与导出的 HTML 一致。
//!
//! 版式参照用户提供的简历模板：单栏紧凑排版，姓名居中，下一行是联系方式；
//! 章节标题为加粗黑体；条目是「机构 | 职位 | 时间」一行，下面是「◇主要工作：」加项目符号列表；
//! 教育背景是「学校 | 专业（学历）| 时间」。

use crate::model::*;

pub const RESUME_CSS: &str = r#"
.sheet { --ink:#000; --sub:#333; width:794px; min-height:1123px; padding:26px 34px 30px; background:#fff; color:var(--ink); font-family:"SimSun","宋体","Songti SC","Noto Serif SC",serif; font-size:12px; line-height:1.5; box-sizing:border-box; }
.sheet * { box-sizing:border-box; }
.sheet .head { position:relative; display:flex; justify-content:center; min-height:100px; padding:0 76px; }
.sheet .head-main { text-align:center; padding-top:8px; }
.sheet .name { font-family:"SimHei","黑体","Microsoft YaHei",sans-serif; font-size:21px; font-weight:700; margin:0; line-height:1.6; letter-spacing:1px; }
.sheet .headline { font-size:12px; margin-top:2px; }
.sheet .contact { font-size:12px; margin-top:6px; }
.sheet .contact i { font-style:normal; font-weight:700; margin:0 5px; }
.sheet .photo { position:absolute; right:0; top:0; width:68px; height:96px; object-fit:cover; }
.sheet .sec { margin-top:8px; }
.sheet .sec-title { font-family:"SimHei","黑体","Microsoft YaHei",sans-serif; font-size:14px; font-weight:700; margin:0 0 2px; line-height:1.5; }
.sheet .row { display:flex; align-items:baseline; gap:12px; }
.sheet .row .fill { flex:1; min-width:0; }
.sheet .row .center { flex:1; min-width:0; text-align:center; }
.sheet .row .bold { font-weight:700; }
.sheet .period { font-family:"Times New Roman","SimSun",serif; font-weight:700; white-space:nowrap; }
.sheet .entry { margin-bottom:4px; }
.sheet .sub-label { font-size:13.3px; margin-top:1px; }
.sheet .bullets { margin:0; padding-left:17px; }
.sheet .bullets li { margin:0; text-align:justify; }
.sheet .brief-line { margin-top:1px; }
.sheet .edu-extra { color:var(--sub); }
.sheet .skill-row { display:flex; gap:8px; }
.sheet .skill-cat { font-weight:700; white-space:nowrap; }
.sheet .summary { margin:0; text-align:justify; }
.sheet mark { background:#fff1b8; color:inherit; padding:0 1px; border-radius:2px; }
.sheet .tag { display:inline-block; font-family:"Microsoft YaHei",sans-serif; font-size:10px; line-height:15px; padding:0 5px; border-radius:8px; background:#e6f4ff; color:#1677ff; margin-left:8px; font-weight:500; vertical-align:middle; }
.sheet.plain .tag { display:none; }
"#;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// 把命中的关键词用 <mark> 包起来（按字符匹配，避免大小写转换改变字节长度）。
fn highlight(text: &str, terms: &[String]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let mut marks = vec![false; chars.len()];
    for term in terms {
        let t: Vec<char> = term.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        if t.is_empty() || t.len() > chars.len() {
            continue;
        }
        for i in 0..=(chars.len() - t.len()) {
            if lower[i..i + t.len()] == t[..] {
                for m in marks.iter_mut().skip(i).take(t.len()) {
                    *m = true;
                }
            }
        }
    }
    let mut out = String::new();
    let mut open = false;
    for (i, c) in chars.iter().enumerate() {
        if marks[i] && !open {
            out.push_str("<mark>");
            open = true;
        }
        if !marks[i] && open {
            out.push_str("</mark>");
            open = false;
        }
        out.push_str(&esc(&c.to_string()));
    }
    if open {
        out.push_str("</mark>");
    }
    out
}

fn section_title(key: &str) -> &'static str {
    match key {
        "summary" => "个人总结",
        "work" => "工作经历",
        "projects" => "项目经历",
        "skills" => "专业技能",
        "education" => "教育背景",
        "extras" => "职称技能",
        _ => "",
    }
}

/// 联系方式一行：「电话：xxx丨邮箱：xxx丨现居地：xxx」。
fn contact_parts(b: &Basics) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if !b.custom_contact.trim().is_empty() {
        // 没有标签的条目显示在联系方式最前面，如「中共党员」。
        out.push((String::new(), b.custom_contact.trim().to_string()));
    }
    for (label, value) in [
        ("电话", &b.phone),
        ("邮箱", &b.email),
        ("现居地", &b.location),
        ("GitHub", &b.github),
        ("网站", &b.website),
    ] {
        let v = value.trim();
        if !v.is_empty() {
            out.push((label.to_string(), v.to_string()));
        }
    }
    out
}

fn render_entry(out: &mut String, it: &TailoredItem, highlight_terms: bool) {
    let class = if it.detail == "brief" { "entry brief" } else { "entry" };
    out.push_str(&format!("<div class=\"{}\">", class));
    out.push_str("<div class=\"row\">");
    // 工作经历：公司 | 职位 | 时间；项目经历：项目名称 | 角色 · 所属组织 | 时间。
    let (org, role) = if it.kind == "project" { (&it.title, &it.subtitle) } else { (&it.subtitle, &it.title) };
    out.push_str(&format!("<span class=\"bold\">{}</span>", esc(org)));
    out.push_str(&format!("<span class=\"center bold\">{}</span>", esc(role)));
    if highlight_terms && it.detail == "detailed" {
        out.push_str("<span class=\"tag\">重点</span>");
    }
    if !it.period.trim().is_empty() {
        out.push_str(&format!("<span class=\"period\">{}</span>", esc(&it.period)));
    }
    out.push_str("</div>");

    if it.detail == "brief" {
        let line = if !it.summary.trim().is_empty() {
            it.summary.trim().to_string()
        } else {
            it.bullets.first().map(|b| b.text.clone()).unwrap_or_default()
        };
        if !line.is_empty() {
            out.push_str(&format!("<div class=\"brief-line\">{}</div>", esc(&line)));
        }
    } else {
        if it.kind == "project" && !it.summary.trim().is_empty() {
            out.push_str(&format!("<div class=\"sub-label\">项目概述：{}</div>", esc(it.summary.trim())));
        }
        if !it.bullets.is_empty() {
            out.push_str("<div class=\"sub-label\">◇主要工作：</div>");
            out.push_str("<ul class=\"bullets\">");
            for b in &it.bullets {
                let body = if highlight_terms && !b.matched.is_empty() {
                    highlight(&b.text, &b.matched)
                } else {
                    esc(&b.text)
                };
                out.push_str(&format!("<li>{}</li>", body));
            }
            out.push_str("</ul>");
        }
    }
    out.push_str("</div>");
}

pub fn render_html(resume: &TailoredResume, title: &str, highlight_terms: bool) -> String {
    let mut out = String::new();
    out.push_str("<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str(&format!("<title>{}</title>\n", esc(title)));
    out.push_str("<style>\nbody { margin:0; background:#f2f4f7; }\n.sheet { margin:24px auto; box-shadow:0 2px 12px rgba(0,0,0,.08); }\n@media print { body { background:#fff; } .sheet { margin:0; box-shadow:none; width:auto; min-height:0; padding:12mm 14mm; } @page { size:A4; margin:0; } }\n");
    out.push_str(RESUME_CSS);
    out.push_str("</style>\n</head>\n<body>\n");
    let sheet_class = if highlight_terms { "sheet" } else { "sheet plain" };
    out.push_str(&format!("<main class=\"{}\">\n", sheet_class));

    let b = &resume.basics;
    out.push_str("<header class=\"head\"><div class=\"head-main\">");
    out.push_str(&format!("<h1 class=\"name\">{}</h1>", esc(&b.name)));
    if !b.headline.trim().is_empty() {
        out.push_str(&format!("<div class=\"headline\">{}</div>", esc(&b.headline)));
    }
    let contact = contact_parts(b);
    if !contact.is_empty() {
        out.push_str("<div class=\"contact\">");
        for (i, (label, value)) in contact.iter().enumerate() {
            if i > 0 {
                out.push_str("<i>丨</i>");
            }
            if label.is_empty() {
                out.push_str(&esc(value));
            } else {
                out.push_str(&format!("{}：{}", esc(label), esc(value)));
            }
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");
    if b.photo.starts_with("data:image/") {
        out.push_str(&format!("<img class=\"photo\" src=\"{}\" alt=\"\">", esc(&b.photo)));
    }
    out.push_str("</header>\n");

    for key in &resume.section_order {
        let title = section_title(key);
        if title.is_empty() {
            continue;
        }
        match key.as_str() {
            "summary" => {
                if resume.summary.trim().is_empty() {
                    continue;
                }
                out.push_str(&format!("<section class=\"sec\"><h2 class=\"sec-title\">{}</h2>", title));
                out.push_str(&format!("<p class=\"summary\">{}</p></section>\n", esc(&resume.summary)));
            }
            "work" | "projects" => {
                let items: Vec<&TailoredItem> = if key == "work" { &resume.work } else { &resume.projects }
                    .iter()
                    .filter(|i| i.included)
                    .collect();
                if items.is_empty() {
                    continue;
                }
                out.push_str(&format!("<section class=\"sec\"><h2 class=\"sec-title\">{}</h2>", title));
                for it in items {
                    render_entry(&mut out, it, highlight_terms);
                }
                out.push_str("</section>\n");
            }
            "skills" => {
                if resume.skills.is_empty() {
                    continue;
                }
                out.push_str(&format!("<section class=\"sec\"><h2 class=\"sec-title\">{}</h2>", title));
                for g in &resume.skills {
                    out.push_str("<div class=\"skill-row\">");
                    out.push_str(&format!("<span class=\"skill-cat\">{}：</span>", esc(&g.category)));
                    out.push_str("<span class=\"skill-items\">");
                    let items: Vec<String> = g
                        .items
                        .iter()
                        .map(|s| {
                            if highlight_terms && s.matched {
                                format!("<b>{}</b>", esc(&s.name))
                            } else {
                                esc(&s.name)
                            }
                        })
                        .collect();
                    out.push_str(&items.join("、"));
                    out.push_str("</span></div>");
                }
                out.push_str("</section>\n");
            }
            "education" => {
                if resume.education.is_empty() {
                    continue;
                }
                out.push_str(&format!("<section class=\"sec\"><h2 class=\"sec-title\">{}</h2>", title));
                for e in &resume.education {
                    out.push_str("<div class=\"row\">");
                    out.push_str(&format!("<span>{}</span>", esc(&e.school)));
                    let major = e.major.trim();
                    let degree = e.degree.trim();
                    let sub = match (major.is_empty(), degree.is_empty()) {
                        (false, false) => format!("{}（{}）", major, degree),
                        (false, true) => major.to_string(),
                        (true, false) => degree.to_string(),
                        (true, true) => String::new(),
                    };
                    out.push_str(&format!("<span class=\"fill\">{}</span>", esc(&sub)));
                    let period = format_period(&e.start, &e.end);
                    if !period.is_empty() {
                        out.push_str(&format!("<span class=\"period\">{}</span>", esc(&period)));
                    }
                    out.push_str("</div>");
                    let extra = [e.gpa.trim(), e.honors.trim()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("；");
                    if !extra.is_empty() {
                        out.push_str(&format!("<div class=\"edu-extra\">{}</div>", esc(&extra)));
                    }
                }
                out.push_str("</section>\n");
            }
            "extras" => {
                if resume.extras.is_empty() {
                    continue;
                }
                out.push_str(&format!("<section class=\"sec\"><h2 class=\"sec-title\">{}</h2>", title));
                out.push_str("<div class=\"cert-line\">");
                let items: Vec<String> = resume
                    .extras
                    .iter()
                    .map(|x| {
                        let mut s = x.title.trim().to_string();
                        if !x.detail.trim().is_empty() {
                            s.push_str(&format!("（{}）", x.detail.trim()));
                        }
                        if !x.period.trim().is_empty() {
                            s.push(' ');
                            s.push_str(x.period.trim());
                        }
                        esc(&s)
                    })
                    .collect();
                out.push_str(&items.join("　"));
                out.push_str("</div></section>\n");
            }
            _ => {}
        }
    }

    out.push_str("</main>\n</body>\n</html>\n");
    out
}

pub fn render_markdown(resume: &TailoredResume) -> String {
    let mut out = String::new();
    let b = &resume.basics;
    out.push_str(&format!("# {}\n\n", b.name));
    let contact: Vec<String> = contact_parts(b)
        .iter()
        .map(|(l, v)| if l.is_empty() { v.clone() } else { format!("{}：{}", l, v) })
        .collect();
    if !contact.is_empty() {
        out.push_str(&format!("{}\n\n", contact.join("丨")));
    }
    for key in &resume.section_order {
        let title = section_title(key);
        if title.is_empty() {
            continue;
        }
        match key.as_str() {
            "summary" => {
                if !resume.summary.trim().is_empty() {
                    out.push_str(&format!("## {}\n\n{}\n\n", title, resume.summary));
                }
            }
            "work" | "projects" => {
                let items: Vec<&TailoredItem> = if key == "work" { &resume.work } else { &resume.projects }
                    .iter()
                    .filter(|i| i.included)
                    .collect();
                if items.is_empty() {
                    continue;
                }
                out.push_str(&format!("## {}\n\n", title));
                for it in items {
                    let mut head = it.subtitle.clone();
                    if !it.title.trim().is_empty() {
                        head.push_str(&format!(" | {}", it.title));
                    }
                    if !it.period.trim().is_empty() {
                        head.push_str(&format!(" | {}", it.period));
                    }
                    out.push_str(&format!("### {}\n\n", head));
                    if it.detail == "brief" {
                        let line = if !it.summary.trim().is_empty() {
                            it.summary.trim().to_string()
                        } else {
                            it.bullets.first().map(|x| x.text.clone()).unwrap_or_default()
                        };
                        if !line.is_empty() {
                            out.push_str(&format!("{}\n\n", line));
                        }
                    } else {
                        if it.kind == "project" && !it.summary.trim().is_empty() {
                            out.push_str(&format!("项目概述：{}\n\n", it.summary.trim()));
                        }
                        if !it.bullets.is_empty() {
                            out.push_str("◇主要工作：\n\n");
                            for bl in &it.bullets {
                                out.push_str(&format!("- {}\n", bl.text));
                            }
                            out.push('\n');
                        }
                    }
                }
            }
            "skills" => {
                if resume.skills.is_empty() {
                    continue;
                }
                out.push_str(&format!("## {}\n\n", title));
                for g in &resume.skills {
                    let items: Vec<String> = g.items.iter().map(|s| s.name.clone()).collect();
                    out.push_str(&format!("- **{}**：{}\n", g.category, items.join("、")));
                }
                out.push('\n');
            }
            "education" => {
                if resume.education.is_empty() {
                    continue;
                }
                out.push_str(&format!("## {}\n\n", title));
                for e in &resume.education {
                    let sub = [e.major.trim(), e.degree.trim()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("（");
                    let sub = if sub.is_empty() { String::new() } else if e.major.trim().is_empty() || e.degree.trim().is_empty() { sub } else { format!("{}）", sub) };
                    let period = format_period(&e.start, &e.end);
                    out.push_str(&format!("- **{}**{}", e.school, if sub.is_empty() { String::new() } else { format!(" | {}", sub) }));
                    if !period.is_empty() {
                        out.push_str(&format!(" | {}", period));
                    }
                    out.push('\n');
                    let extra = [e.gpa.trim(), e.honors.trim()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("；");
                    if !extra.is_empty() {
                        out.push_str(&format!("  {}\n", extra));
                    }
                }
                out.push('\n');
            }
            "extras" => {
                if resume.extras.is_empty() {
                    continue;
                }
                out.push_str(&format!("## {}\n\n", title));
                let items: Vec<String> = resume
                    .extras
                    .iter()
                    .map(|x| {
                        let mut s = x.title.trim().to_string();
                        if !x.detail.trim().is_empty() {
                            s.push_str(&format!("（{}）", x.detail.trim()));
                        }
                        if !x.period.trim().is_empty() {
                            s.push(' ');
                            s.push_str(x.period.trim());
                        }
                        s
                    })
                    .collect();
                out.push_str(&format!("{}\n\n", items.join("　")));
            }
            _ => {}
        }
    }
    out
}
