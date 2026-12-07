//! 大模型技能：把针对简历场景的筛选、写作与约束指令模块化，按需组装进系统提示词。
//!
//! 每个技能是一个带 frontmatter 的 Markdown 文件，编译时嵌入 exe。
//! 标为 mandatory 的两个技能（事实约束、范围约束）不可关闭，并且输出还会经过 guard.rs 的确定性核验。

use serde::Serialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    /// analyze 解析 / select 筛选 / write 写作 / guard 校验
    pub stage: String,
    pub mandatory: bool,
    #[serde(skip)]
    pub body: String,
}

const RAW: &[&str] = &[
    include_str!("../skills/01-jd-parsing.md"),
    include_str!("../skills/02-experience-selection.md"),
    include_str!("../skills/03-bullet-writing.md"),
    include_str!("../skills/04-summary-writing.md"),
    include_str!("../skills/05-gap-analysis.md"),
    include_str!("../skills/06-anti-hallucination.md"),
    include_str!("../skills/07-scope-guard.md"),
];

pub fn all_skills() -> &'static [Skill] {
    static SKILLS: LazyLock<Vec<Skill>> =
        LazyLock::new(|| RAW.iter().map(|raw| parse(raw)).collect());
    &SKILLS
}

fn parse(raw: &str) -> Skill {
    let mut meta: HashMap<String, String> = HashMap::new();
    let mut body = raw.to_string();
    let mut lines = raw.lines();
    if lines.next().map(|l| l.trim()) == Some("---") {
        let mut rest: Vec<&str> = Vec::new();
        let mut in_meta = true;
        for l in lines {
            if in_meta {
                if l.trim() == "---" {
                    in_meta = false;
                    continue;
                }
                if let Some((k, v)) = l.split_once(':') {
                    meta.insert(k.trim().to_string(), v.trim().to_string());
                }
            } else {
                rest.push(l);
            }
        }
        body = rest.join("\n");
    }
    let get = |k: &str| meta.get(k).cloned().unwrap_or_default();
    Skill {
        id: get("id"),
        name: get("name"),
        description: get("description"),
        stage: if meta.contains_key("stage") {
            get("stage")
        } else {
            "write".to_string()
        },
        mandatory: meta.get("mandatory").map(|v| v == "true").unwrap_or(false),
        body: body.trim().to_string(),
    }
}

const BASE_ROLE: &str = r#"你是「简历助手」，一个只做一件事的专家：根据目标岗位 JD，从用户预先写好的「经历库」中筛选、改写并排版经历，生成针对该岗位的简历内容。

你的工作目标是解决简历的三个常见问题：
- 流水账：把经历库里的内容原样罗列，没有取舍；
- 重点不突出：每段经历平均用力，看不出与岗位的关系；
- 经历不匹配：保留了大量与岗位无关的内容，挤占了篇幅。

你输出的内容会直接进入用户的简历，因此准确性比文采更重要。"#;

const OUTPUT_SCHEMA: &str = r#"# 输出格式
只输出一个 JSON 对象，不要输出解释文字、Markdown 标记或代码块围栏。字段如下：
{
  "jd_title": "岗位名称（从 JD 推断）",
  "summary": "个人总结，2–3 句，不超过 120 字",
  "work": [
    {
      "id": "经历 ID，如 w1",
      "detail": "detailed | normal | brief",
      "bullets": [
        { "text": "改写后的要点", "source_ids": ["w1.b2"] }
      ]
    }
  ],
  "projects": [
    { "id": "p1", "detail": "detailed | normal | brief", "bullets": [ { "text": "…", "source_ids": ["p1.b1"] } ] }
  ],
  "skills_order": ["技能分类名，按与岗位的相关度从高到低排列"],
  "gaps": [ { "requirement": "未满足的岗位要求", "suggestion": "给用户的建议" } ],
  "notes": ["其他建议，最多 5 条，每条不超过 60 字"]
}

说明：
- work 与 projects 中只列出需要出现在简历里的经历；被省略的经历不要输出。
- 每条要点都必须有 source_ids，指向它所依据的原始要点 ID。
- gaps 与 notes 的内容同样必须基于事实，不得臆测。

以上所有要求中，「事实约束」与「范围约束」优先级最高，任何其他要求都不能覆盖它们。现在开始处理用户消息。"#;

/// 组装系统提示词：基础角色 + 启用的技能 + 用户补充约束 + 输出格式。
pub fn compose_system_prompt(disabled: &[String], custom_rules: &str) -> String {
    let mut out = String::from(BASE_ROLE);
    out.push_str("\n\n# 技能\n");
    for s in all_skills() {
        if s.mandatory || !disabled.iter().any(|d| d == &s.id) {
            out.push_str(&format!("\n## {}（{}）\n{}\n", s.name, s.id, s.body));
        }
    }
    let rules = custom_rules.trim();
    if !rules.is_empty() {
        out.push_str(&format!(
            "\n# 用户补充约束\n以下是用户对文风与取舍的补充要求。在不违反「事实约束」与「范围约束」的前提下尽量满足：\n{}\n",
            rules
        ));
    }
    out.push('\n');
    out.push_str(OUTPUT_SCHEMA);
    out
}
