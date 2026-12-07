//! 文本处理：归一化、分词、同义词归一、关键词词典、要点前缀清理、数字与二元组工具。
//! 离线规则引擎和防幻觉校验都建立在这一层之上。

use jieba_rs::Jieba;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub fn jieba() -> &'static Jieba {
    static JIEBA: LazyLock<Jieba> = LazyLock::new(Jieba::new);
    &JIEBA
}

pub static NUMBER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").unwrap());
pub static ASCII_TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z][A-Za-z0-9+#._\-/]{0,23}").unwrap());
pub static YM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"((?:19|20)\d{2})\s*[-./年]?\s*(\d{1,2})?").unwrap());
pub static YEAR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d{1,2})\s*(?:[-~～至到]\s*(\d{1,2})\s*)?\s*年").unwrap());

// ───────────────────────────── 归一化与匹配 ─────────────────────────────

/// 转小写，并把全角 ASCII 字符折叠成半角。
pub fn normalize_ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = if ('\u{FF01}'..='\u{FF5E}').contains(&c) {
            char::from_u32(c as u32 - 0xFEE0).unwrap_or(c)
        } else if c == '\u{3000}' {
            ' '
        } else {
            c
        };
        out.extend(c.to_lowercase());
    }
    out
}

pub fn is_cjk(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c) || ('\u{3400}'..='\u{4dbf}').contains(&c)
}

pub fn is_ascii_term(term: &str) -> bool {
    term.chars().all(|c| c.is_ascii()) && term.chars().any(|c| c.is_ascii_alphanumeric())
}

fn boundary_ok(hay: &str, i: usize, end: usize) -> bool {
    let before = hay[..i]
        .chars()
        .next_back()
        .map(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '+' || c == '#'))
        .unwrap_or(true);
    let after = hay[end..]
        .chars()
        .next()
        .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(true);
    before && after
}

/// 统计词项在文本中出现的次数。ASCII 词项要求两侧不是字母数字（避免 "go" 命中 "google"）。
pub fn count_term(hay: &str, term: &str) -> usize {
    if term.is_empty() || term.len() > hay.len() {
        return 0;
    }
    let ascii = is_ascii_term(term);
    let mut count = 0usize;
    let mut from = 0usize;
    while let Some(pos) = hay[from..].find(term) {
        let i = from + pos;
        let end = i + term.len();
        if !ascii || boundary_ok(hay, i, end) {
            count += 1;
            from = end;
        } else {
            from = i + 1;
        }
    }
    count
}

pub fn contains_term(hay: &str, term: &str) -> bool {
    count_term(hay, term) > 0
}

// ───────────────────────────── 数字 / 二元组 ─────────────────────────────

pub fn number_tokens(s: &str) -> Vec<String> {
    NUMBER_RE
        .find_iter(s)
        .map(|m| m.as_str().to_string())
        .collect()
}

/// 生成文本中第一个在来源文本里找不到出处的数字。
pub fn first_unbacked_number(generated: &str, sources: &[&str]) -> Option<String> {
    let allowed: HashSet<String> = sources.iter().flat_map(|s| number_tokens(s)).collect();
    number_tokens(generated)
        .into_iter()
        .find(|n| !allowed.contains(n))
}

fn cjk_bigrams(s: &str) -> HashSet<(char, char)> {
    let chars: Vec<char> = s.chars().filter(|c| is_cjk(*c)).collect();
    chars.windows(2).map(|w| (w[0], w[1])).collect()
}

/// 生成文本的汉字二元组有多少比例能在来源文本中找到（衡量改写幅度）。
pub fn bigram_overlap(generated: &str, sources: &[&str]) -> f32 {
    let g = cjk_bigrams(generated);
    if g.is_empty() {
        return 1.0;
    }
    let mut src: HashSet<(char, char)> = HashSet::new();
    for s in sources {
        src.extend(cjk_bigrams(s));
    }
    let hit = g.iter().filter(|b| src.contains(b)).count();
    hit as f32 / g.len() as f32
}

/// 提取文本中的 ASCII 词项（技术名词、缩写等），用于"新增术语"检测。
pub fn ascii_tokens(s: &str) -> Vec<String> {
    let lower = normalize_ascii(s);
    let mut out: Vec<String> = Vec::new();
    for m in ASCII_TOKEN_RE.find_iter(&lower) {
        let tok = m
            .as_str()
            .trim_matches(|c| c == '.' || c == '-' || c == '/' || c == '_');
        if tok.len() < 2 || EN_STOPWORDS.contains(&tok) {
            continue;
        }
        if !out.iter().any(|x| x == tok) {
            out.push(tok.to_string());
        }
    }
    out
}

pub fn truncate_chars(s: &str, n: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= n {
        return t.to_string();
    }
    let mut out: String = t.chars().take(n).collect();
    out.push('…');
    out
}

/// 取一句话里最靠前的一段（到第一个逗号/分号为止），用于离线生成个人总结。
pub fn first_clause(s: &str, min_len: usize, max_len: usize) -> String {
    let mut out = String::new();
    for part in s.split(['，', '；', '。', ';', ',']) {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('，');
        }
        out.push_str(p);
        if out.chars().count() >= min_len {
            break;
        }
    }
    truncate_chars(&out, max_len)
}

/// 去掉行首的编号或项目符号，返回正文；没有前缀时返回原串。
pub fn strip_bullet_prefix(line: &str) -> &str {
    let s = line.trim_start();
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return s;
    }
    let mut i = 0usize;
    if "([（【[".contains(chars[0]) {
        let close = match chars[0] {
            '(' => ')',
            '[' => ']',
            '（' => '）',
            '【' => '】',
            _ => ' ',
        };
        for j in 1..chars.len().min(6) {
            if chars[j] == close {
                let inner: String = chars[1..j].iter().collect();
                if is_enum_token(&inner) {
                    i = j + 1;
                    while i < chars.len() && "、.．:：)）".contains(chars[i]) {
                        i += 1;
                    }
                }
                break;
            }
        }
    } else if chars[0].is_ascii_digit() {
        let mut j = 0;
        while j < chars.len() && j < 2 && chars[j].is_ascii_digit() {
            j += 1;
        }
        if j < chars.len() && "、.．)）:：".contains(chars[j]) {
            // "1.5 倍" 这类不是编号
            let next_is_digit = chars.get(j + 1).map_or(false, |c| c.is_ascii_digit());
            if !next_is_digit {
                i = j + 1;
            }
        } else if j < chars.len() && chars[j].is_whitespace() {
            i = j;
        }
    } else if "一二三四五六七八九十".contains(chars[0])
        && chars.len() > 1
        && "、.．".contains(chars[1])
    {
        i = 2;
    } else if "•·▪◦‣-–—*➢➣✔✓▶►".contains(chars[0]) {
        i = 1;
    } else if ('\u{2460}'..='\u{2473}').contains(&chars[0]) {
        i = 1;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    if i == 0 {
        return s;
    }
    let byte = s.char_indices().nth(i).map(|(b, _)| b).unwrap_or(s.len());
    &s[byte..]
}

fn is_enum_token(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 3
        && s.chars().all(|c| {
            c.is_ascii_digit() || "一二三四五六七八九十".contains(c) || c.is_ascii_alphabetic()
        })
}

// ───────────────────────────── 同义词 ─────────────────────────────

/// (规范词, 变体)。匹配时所有变体都会参与检索，关键词统计时合并到规范词。
pub static SYNONYMS: &[(&str, &[&str])] = &[
    ("kubernetes", &["k8s", "k8s集群", "kubernetes集群"]),
    ("go", &["golang", "go语言"]),
    ("javascript", &["js", "ecmascript", "es6"]),
    ("typescript", &["ts"]),
    ("node.js", &["nodejs", "node"]),
    ("react", &["react.js", "reactjs"]),
    ("vue", &["vue.js", "vuejs", "vue2", "vue3"]),
    ("spring boot", &["springboot", "spring-boot"]),
    ("spring cloud", &["springcloud", "spring-cloud"]),
    ("c++", &["cpp", "c plus plus"]),
    ("c#", &["csharp", "c sharp"]),
    ("net", &[".net", "dotnet", "asp.net"]),
    ("postgresql", &["postgres", "pg"]),
    ("mysql", &["my sql"]),
    ("elasticsearch", &["elastic search", "es检索"]),
    ("kafka", &["apache kafka"]),
    ("rabbitmq", &["rabbit mq"]),
    ("rocketmq", &["rocket mq"]),
    ("ci/cd", &["cicd", "ci-cd"]),
    ("llm", &["大模型", "大语言模型", "large language model"]),
    ("rag", &["检索增强生成", "检索增强"]),
    ("agent", &["智能体", "ai agent", "ai智能体"]),
    ("nlp", &["自然语言处理"]),
    ("机器学习", &["machine learning"]),
    ("深度学习", &["deep learning"]),
    (
        "微服务",
        &["微服务架构", "微服务化", "microservice", "microservices"],
    ),
    ("高并发", &["海量并发", "高并发场景", "大并发"]),
    ("高可用", &["高可用性"]),
    ("分布式", &["分布式系统", "分布式架构", "distributed"]),
    ("性能优化", &["性能调优", "性能提升", "性能改进"]),
    ("数据分析", &["数据分析师", "数据洞察"]),
    ("数据仓库", &["数仓", "data warehouse"]),
    ("a/b测试", &["ab测试", "ab实验", "a/b实验", "abtest"]),
    ("团队管理", &["带团队", "团队建设", "人员管理"]),
    ("跨部门协作", &["跨团队协作", "跨部门沟通", "协同推进"]),
    ("架构设计", &["系统架构设计", "技术架构", "架构设计能力"]),
    ("英语", &["english", "英语能力", "英文"]),
    ("用户增长", &["增长策略", "用户增长策略"]),
    ("产品规划", &["产品路线", "产品规划能力"]),
    ("需求分析", &["需求调研", "需求梳理"]),
    ("项目管理", &["项目推进", "项目协调"]),
    ("持续集成", &["持续交付", "自动化部署"]),
    ("容器化", &["docker容器"]),
    ("测试", &["软件测试"]),
    ("安全", &["安全性"]),
];

fn synonym_map() -> &'static HashMap<String, String> {
    static MAP: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
        let mut m = HashMap::new();
        for (canon, variants) in SYNONYMS {
            m.insert((*canon).to_string(), (*canon).to_string());
            for v in *variants {
                m.insert((*v).to_string(), (*canon).to_string());
            }
        }
        m
    });
    &MAP
}

/// 把词项归一到规范词（输入需已转小写）。
pub fn canon(term: &str) -> String {
    synonym_map()
        .get(term)
        .cloned()
        .unwrap_or_else(|| term.to_string())
}

/// 某个规范词的全部检索形式。
pub fn forms_for(key: &str) -> Vec<String> {
    let mut forms = vec![key.to_string()];
    for (canon, variants) in SYNONYMS {
        if *canon == key {
            for v in *variants {
                forms.push((*v).to_string());
            }
        }
    }
    forms
}

// ───────────────────────────── 词典 ─────────────────────────────

/// 技能词 / 领域词 / 岗位名。命中词典的词在 JD 关键词抽取时权重更高。
pub static DICT_TERMS: &[&str] = &[
    // 软技能
    "沟通能力",
    "团队合作",
    "团队协作",
    "跨部门协作",
    "跨团队协作",
    "抗压能力",
    "学习能力",
    "解决问题",
    "分析能力",
    "逻辑思维",
    "责任心",
    "执行力",
    "推动力",
    "影响力",
    "领导力",
    "团队管理",
    "人员管理",
    "项目管理",
    "时间管理",
    "目标管理",
    "英语能力",
    "文档能力",
    "演讲能力",
    "谈判能力",
    "客户沟通",
    "汇报能力",
    "自驱力",
    "结果导向",
    "数据驱动",
    // 后端 / 架构 / 基础设施
    "高并发",
    "高可用",
    "分布式",
    "分布式系统",
    "微服务",
    "性能优化",
    "架构设计",
    "系统设计",
    "领域驱动",
    "中间件",
    "消息队列",
    "缓存",
    "分布式缓存",
    "数据库",
    "数据库优化",
    "慢查询",
    "分库分表",
    "读写分离",
    "索引优化",
    "负载均衡",
    "服务治理",
    "熔断",
    "限流",
    "降级",
    "链路追踪",
    "监控告警",
    "日志系统",
    "容量规划",
    "故障排查",
    "容灾",
    "多活",
    "容器化",
    "云原生",
    "虚拟化",
    "持续集成",
    "持续交付",
    "自动化部署",
    "单元测试",
    "自动化测试",
    "集成测试",
    "性能测试",
    "代码评审",
    "代码规范",
    "技术选型",
    "技术方案",
    "敏捷开发",
    "重构",
    "线上运维",
    "稳定性",
    "数据安全",
    "网络安全",
    "信息安全",
    "加密",
    "鉴权",
    "权限管理",
    "接口设计",
    "高性能",
    "低延迟",
    "吞吐量",
    "实时性",
    "幂等",
    "一致性",
    "事务",
    "并发编程",
    "网络编程",
    "异步编程",
    "内存管理",
    "垃圾回收",
    "操作系统",
    "内核",
    "运维",
    "可观测性",
    "灰度发布",
    "全链路压测",
    "技术债",
    "代码质量",
    "工程化",
    "组件化",
    "插件化",
    "配置中心",
    "注册中心",
    "网关",
    "搜索引擎",
    "对象存储",
    "时序数据库",
    "图数据库",
    "关系型数据库",
    "非关系型数据库",
    "数据湖",
    "数据仓库",
    "数据中台",
    "埋点",
    // 数据 / AI
    "数据分析",
    "数据挖掘",
    "数据清洗",
    "数据建模",
    "数据治理",
    "指标体系",
    "报表",
    "可视化",
    "商业分析",
    "经营分析",
    "机器学习",
    "深度学习",
    "强化学习",
    "自然语言处理",
    "计算机视觉",
    "语音识别",
    "推荐系统",
    "搜索系统",
    "广告系统",
    "算法优化",
    "特征工程",
    "模型训练",
    "模型部署",
    "模型微调",
    "推理优化",
    "大模型",
    "提示词",
    "智能体",
    "知识库",
    "向量检索",
    "检索增强",
    "多模态",
    "A/B测试",
    "用户画像",
    "增长策略",
    "用户增长",
    "留存",
    "转化率",
    "漏斗分析",
    "归因分析",
    "实时计算",
    "流式计算",
    "离线计算",
    "大数据",
    // 前端 / 移动 / 设计
    "前端",
    "前端工程化",
    "组件库",
    "响应式",
    "浏览器",
    "小程序",
    "移动端",
    "跨端",
    "混合开发",
    "交互设计",
    "用户体验",
    "界面设计",
    "原型设计",
    "视觉设计",
    "设计规范",
    "无障碍",
    "国际化",
    "本地化",
    "兼容性",
    "服务端渲染",
    "微前端",
    "状态管理",
    "性能调优",
    // 产品 / 运营 / 市场 / 销售
    "产品规划",
    "产品设计",
    "需求分析",
    "用户研究",
    "竞品分析",
    "产品运营",
    "用户运营",
    "内容运营",
    "活动运营",
    "社群运营",
    "新媒体",
    "私域",
    "直播",
    "电商",
    "拉新",
    "促活",
    "复购",
    "品牌",
    "品牌营销",
    "市场推广",
    "渠道",
    "渠道管理",
    "投放",
    "营销策划",
    "活动策划",
    "文案",
    "短视频",
    "商务拓展",
    "大客户",
    "客户关系",
    "销售管理",
    "销售技巧",
    "售前",
    "售后",
    "客户成功",
    "解决方案",
    "商业化",
    "变现",
    "商业模式",
    "GMV",
    "ROI",
    "客单价",
    "毛利率",
    "预算",
    "成本",
    "效率",
    "质量",
    "交付",
    "履约",
    "增长",
    "规模",
    "从0到1",
    "0到1",
    "1到N",
    "商业洞察",
    "市场调研",
    "品牌策略",
    // 职能
    "招聘",
    "人才盘点",
    "绩效管理",
    "薪酬绩效",
    "员工关系",
    "培训发展",
    "组织发展",
    "人才发展",
    "行政",
    "法务",
    "合规",
    "审计",
    "财务分析",
    "预算管理",
    "成本控制",
    "会计",
    "税务",
    "资金",
    "供应链",
    "采购",
    "库存管理",
    "物流",
    "仓储",
    "质量管理",
    "流程优化",
    "制度建设",
    "风险管理",
    "敏捷",
    // 行业 / 业务
    "金融",
    "支付",
    "清结算",
    "风控",
    "反欺诈",
    "信贷",
    "保险",
    "证券",
    "交易",
    "订单",
    "制造",
    "零售",
    "教育",
    "医疗",
    "出行",
    "游戏",
    "社交",
    "视频",
    "地图",
    "物联网",
    "车联网",
    "智能硬件",
    "机器人",
    "自动驾驶",
    "能源",
    "政务",
    "企业服务",
    "云计算",
    "区块链",
    "出海",
    // 岗位名
    "产品经理",
    "后端工程师",
    "前端工程师",
    "全栈工程师",
    "算法工程师",
    "数据工程师",
    "测试工程师",
    "运维工程师",
    "安全工程师",
    "数据分析师",
    "数据科学家",
    "机器学习工程师",
    "大模型工程师",
    "客户端工程师",
    "嵌入式工程师",
    "硬件工程师",
    "系统工程师",
    "网络工程师",
    "架构师",
    "解决方案架构师",
    "技术经理",
    "研发经理",
    "技术总监",
    "产品总监",
    "运营总监",
    "市场经理",
    "品牌经理",
    "销售经理",
    "客户经理",
    "项目经理",
    "运营专员",
    "销售专员",
    "人力资源",
    "财务经理",
    "交互设计师",
    "平面设计师",
    "用户研究员",
    "商业分析师",
    "增长黑客",
    "敏捷教练",
    // 通用方向词（只保留有区分度的；纯泛词见停用词表）
    "测试",
    "开发",
    "设计",
    "运营",
    "销售",
    "市场",
    "管理",
    "产品",
    "项目",
    "业务",
    "研发",
    "实施",
    "维护",
    "支持",
    "客服",
    "咨询",
    "研究",
    "分析",
    "策划",
    "推广",
    "写作",
    "翻译",
    "教学",
    "培训",
    "财务",
    "人事",
    "安全",
    "部署",
    "监控",
    "调优",
    "排查",
    "建模",
    "编码",
    "复盘",
    "留存",
    "转化",
    "活跃",
    "营收",
    "利润",
    "可靠性",
    "易用性",
    "可扩展性",
    "可维护性",
];

/// 预归一化的词典（避免逐行重复转换）。
pub fn dict_entries() -> &'static Vec<(String, &'static str)> {
    static ENTRIES: LazyLock<Vec<(String, &'static str)>> = LazyLock::new(|| {
        DICT_TERMS
            .iter()
            .map(|t| (normalize_ascii(t), *t))
            .collect()
    });
    &ENTRIES
}

pub static ASCII_SHORT: &[&str] = &["c", "r"];

pub static EN_STOPWORDS: &[&str] = &[
    "and",
    "or",
    "the",
    "a",
    "an",
    "of",
    "to",
    "in",
    "for",
    "with",
    "on",
    "at",
    "as",
    "is",
    "are",
    "be",
    "by",
    "from",
    "this",
    "that",
    "you",
    "we",
    "our",
    "your",
    "their",
    "will",
    "can",
    "may",
    "must",
    "should",
    "have",
    "has",
    "had",
    "do",
    "does",
    "not",
    "no",
    "plus",
    "bonus",
    "nice",
    "team",
    "work",
    "experience",
    "years",
    "year",
    "ability",
    "skills",
    "skill",
    "strong",
    "good",
    "excellent",
    "familiar",
    "proficient",
    "knowledge",
    "related",
    "etc",
    "via",
    "using",
    "use",
    "used",
    "build",
    "building",
    "develop",
    "developing",
    "design",
    "designing",
    "other",
    "others",
    "such",
    "like",
    "including",
    "include",
    "includes",
    "new",
    "well",
    "level",
    "high",
    "low",
    "large",
    "scale",
    "system",
    "systems",
    "software",
    "engineer",
    "developer",
    "development",
    "working",
    "job",
    "position",
    "role",
    "requirements",
    "responsibilities",
    "qualifications",
    "preferred",
    "degree",
    "bachelor",
    "master",
    "phd",
    "university",
    "college",
    "company",
    "business",
    "product",
    "project",
    "projects",
    "teams",
    "people",
    "management",
    "manage",
    "lead",
    "leading",
    "own",
    "deliver",
    "delivery",
    "drive",
    "driving",
    "make",
    "making",
    "help",
    "support",
    "supporting",
    "ensure",
    "ensuring",
    "provide",
    "providing",
    "able",
    "willing",
    "perk",
    "perks",
    "benefits",
    "salary",
    "location",
    "city",
    "apply",
    "please",
    "email",
    "resume",
    "ideal",
    "candidate",
    "candidates",
    "looking",
    "join",
    "us",
    "what",
    "who",
    "how",
    "why",
    "when",
    "where",
    "which",
    "all",
    "any",
    "both",
    "each",
    "few",
    "more",
    "most",
    "some",
    "than",
    "too",
    "very",
    "just",
    "also",
    "into",
    "over",
    "after",
    "before",
    "between",
    "under",
    "again",
    "further",
    "then",
    "once",
    "here",
    "there",
    "same",
    "so",
    "these",
    "those",
    "through",
    "during",
    "until",
    "while",
    "about",
    "above",
    "below",
    "up",
    "down",
    "out",
    "off",
    "it",
    "its",
    "they",
    "them",
    "he",
    "she",
    "his",
    "her",
    "i",
    "me",
    "my",
    "mine",
    "ours",
    "cv",
    "zh",
    "cn",
    "en",
];

pub static CN_STOPWORDS: &[&str] = &[
    "的",
    "了",
    "和",
    "与",
    "及",
    "或",
    "以及",
    "或者",
    "等",
    "等等",
    "是",
    "在",
    "有",
    "对",
    "为",
    "以",
    "于",
    "将",
    "把",
    "被",
    "让",
    "给",
    "向",
    "从",
    "到",
    "由",
    "因",
    "因为",
    "所以",
    "因此",
    "但",
    "但是",
    "而",
    "且",
    "并且",
    "如果",
    "若",
    "则",
    "就",
    "都",
    "也",
    "还",
    "又",
    "再",
    "更",
    "最",
    "很",
    "太",
    "非常",
    "十分",
    "比较",
    "相对",
    "特别",
    "尤其",
    "优先",
    "加分",
    "熟悉",
    "精通",
    "熟练",
    "掌握",
    "了解",
    "具备",
    "具有",
    "拥有",
    "能够",
    "能",
    "会",
    "可以",
    "善于",
    "擅长",
    "负责",
    "参与",
    "主导",
    "协助",
    "配合",
    "完成",
    "进行",
    "开展",
    "推动",
    "推进",
    "制定",
    "搭建",
    "建设",
    "实现",
    "优化",
    "提升",
    "提供",
    "保证",
    "确保",
    "达成",
    "相关",
    "以上",
    "以下",
    "左右",
    "经验",
    "能力",
    "技能",
    "知识",
    "背景",
    "学历",
    "学位",
    "专业",
    "工作",
    "岗位",
    "职位",
    "职责",
    "要求",
    "任职",
    "资格",
    "条件",
    "优先考虑",
    "良好",
    "较强",
    "优秀",
    "出色",
    "扎实",
    "丰富",
    "一定",
    "我们",
    "你",
    "您",
    "团队",
    "公司",
    "企业",
    "单位",
    "部门",
    "用户",
    "客户",
    "人员",
    "同事",
    "领导",
    "老板",
    "需求",
    "目标",
    "结果",
    "过程",
    "方式",
    "方法",
    "手段",
    "环境",
    "场景",
    "领域",
    "行业",
    "城市",
    "地点",
    "人数",
    "融资",
    "上市",
    "成立",
    "发展",
    "阶段",
    "使命",
    "愿景",
    "价值观",
    "福利",
    "待遇",
    "薪资",
    "岗位职责",
    "工作职责",
    "任职要求",
    "职位描述",
    "岗位要求",
    "任职资格",
    "工作内容",
    "加分项",
    "团队介绍",
    "公司介绍",
    "关于我们",
    "及以上",
    "以上学历",
    "者优先",
    "优先者",
    "工作年限",
    "年以上",
    "年龄",
    "性别",
    "工作经验",
    "项目经验",
    "实习经验",
    "使用",
    "运用",
    "基于",
    "通过",
    "采用",
    "利用",
    "针对",
    "根据",
    "按照",
    "结合",
    "围绕",
    "面向",
    "日常",
    "主要",
    "核心",
    "关键",
    "重要",
    "独立",
    "主动",
    "积极",
    "认真",
    "细致",
    "耐心",
    "踏实",
    "勤奋",
    "吃苦",
    "耐劳",
    "开朗",
    "性格",
    "抗压",
    "承压",
    "自我",
    "个人",
    "自身",
    "其他",
    "其它",
    "所有",
    "全部",
    "部分",
    "一个",
    "一种",
    "一些",
    "一项",
    "一类",
    "一次",
    "一起",
    "一致",
    "一般",
    "一样",
    "一直",
    "已经",
    "正在",
    "将要",
    "可能",
    "需要",
    "必须",
    "应该",
    "应当",
    "愿意",
    "希望",
    "喜欢",
    "热爱",
    "感兴趣",
    "热情",
    "激情",
    "态度",
    "精神",
    "意识",
    "观念",
    "思维",
    "习惯",
    "品质",
    "素质",
    "修养",
    "形象",
    "气质",
    "表达",
    "理解",
    "倾听",
    "协调",
    "组织",
    "安排",
    "计划",
    "控制",
    "检查",
    "审核",
    "审批",
    "确认",
    "反馈",
    "回复",
    "处理",
    "解决",
    "跟进",
    "落实",
    "贯彻",
    "执行",
    "以及",
    "并且",
    "同时",
    "并且",
    "不仅",
    "不但",
    "而是",
    "还是",
    "或者",
    "此外",
    "另外",
    "其中",
    "之间",
    "之上",
    "之下",
    "之内",
    "之外",
    "之后",
    "之前",
    "时候",
    "时间",
    "内容",
    "情况",
    "问题",
    "方面",
    "部分",
    "过程",
    "状态",
    "水平",
    "程度",
    "范围",
    "对象",
    "任务",
    "事情",
    "项目经验",
    "优先",
    "优先考虑",
    "加分项",
    "加分",
    "优先者",
    "更好",
    "更佳",
    "尤佳",
    "语言",
    // 泛词：单独出现时没有区分度，复合词（架构设计、数据分析、接口设计…）仍在词典里
    "技术",
    "服务",
    "系统",
    "平台",
    "应用",
    "网站",
    "客户端",
    "后台",
    "中台",
    "架构",
    "框架",
    "工具",
    "脚本",
    "数据",
    "算法",
    "模型",
    "策略",
    "方案",
    "报告",
    "文档",
    "流程",
    "规范",
    "标准",
    "制度",
    "计算机",
    "软件",
    "互联网",
    "接口",
    "集群",
    "并发",
    "规划",
    "协作",
    "沟通",
    "汇报",
    "评审",
    "治理",
    "拆分",
    "服务端",
    // 学历词：由硬性条件单独校验，不作为关键词
    "本科",
    "硕士",
    "博士",
    "大专",
    "专科",
    "计算机相关",
    "相关专业",
    "专业相关",
    "本科及以上",
    "硕士及以上",
    "大专及以上",
    "博士及以上",
    "统招",
    "全日制",
    "非全日制",
    "应届",
    "毕业生",
    "实习生",
    "实习",
    "全职",
    "兼职",
    "坐班",
    "出差",
    "加班",
    "双休",
    "五险一金",
    "社保",
    "公积金",
    "年终奖",
    "期权",
    "股票",
    "晋升",
    "培训",
    "导师",
    "扁平",
    "氛围",
];
