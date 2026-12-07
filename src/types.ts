// 与 Rust 后端一一对应的数据结构（JSON 为 camelCase）。

export interface Bullet {
  id: string;
  text: string;
  tags: string[];
}

export interface WorkItem {
  id: string;
  company: string;
  title: string;
  department: string;
  location: string;
  start: string;
  end: string;
  summary: string;
  tags: string[];
  bullets: Bullet[];
}

export interface ProjectItem {
  id: string;
  name: string;
  role: string;
  organization: string;
  start: string;
  end: string;
  link: string;
  summary: string;
  tags: string[];
  bullets: Bullet[];
}

export interface EducationItem {
  id: string;
  school: string;
  degree: string;
  major: string;
  start: string;
  end: string;
  gpa: string;
  honors: string;
}

export interface SkillGroup {
  id: string;
  category: string;
  items: string[];
}

export interface ExtraItem {
  id: string;
  category: string;
  title: string;
  period: string;
  detail: string;
}

export interface Basics {
  name: string;
  headline: string;
  phone: string;
  email: string;
  location: string;
  website: string;
  github: string;
  /** 证件照（data:image/... 的 data URL，可为空）。 */
  photo: string;
  /** 联系方式一行的补充内容，显示在最前面（如「中共党员」）。 */
  customContact: string;
  summary: string;
  yearsOfExperience: number | null;
}

export interface Profile {
  basics: Basics;
  work: WorkItem[];
  projects: ProjectItem[];
  education: EducationItem[];
  skills: SkillGroup[];
  extras: ExtraItem[];
  isSample: boolean;
}

// ───────────── 针对性简历 ─────────────

export type DetailLevel = 'detailed' | 'normal' | 'brief' | 'omitted';

export interface TailoredBullet {
  id: string;
  text: string;
  sourceIds: string[];
  sourceTexts: string[];
  matched: string[];
  emphasized: boolean;
  /** llm 大模型改写 / source 原文 */
  origin: string;
  warnings: string[];
  score: number;
}

export interface TailoredItem {
  id: string;
  /** work / project */
  kind: string;
  title: string;
  subtitle: string;
  period: string;
  location: string;
  link: string;
  detail: DetailLevel | string;
  score: number;
  relevance: number;
  reason: string;
  summary: string;
  tags: string[];
  bullets: TailoredBullet[];
  included: boolean;
}

export interface SkillItem {
  name: string;
  matched: boolean;
}

export interface TailoredSkill {
  category: string;
  items: SkillItem[];
  score: number;
}

export interface TailoredResume {
  basics: Basics;
  summary: string;
  summaryOrigin: string;
  work: TailoredItem[];
  projects: TailoredItem[];
  skills: TailoredSkill[];
  education: EducationItem[];
  extras: ExtraItem[];
  sectionOrder: string[];
}

// ───────────── JD 解析 ─────────────

export interface Evidence {
  itemId: string;
  itemTitle: string;
  bulletId: string;
  snippet: string;
}

export interface Requirement {
  id: string;
  text: string;
  /** duty 职责 / must 必备 / nice 加分 */
  kind: string;
  weight: number;
  keywords: string[];
  coverage: number;
  covered: boolean;
  evidence: Evidence | null;
}

export interface Keyword {
  term: string;
  key: string;
  weight: number;
  kind: string;
  count: number;
  matched: boolean;
  matchedIn: string[];
}

export interface HardConstraint {
  label: string;
  required: string;
  actual: string;
  met: boolean;
}

export interface JdAnalysis {
  title: string;
  requirements: Requirement[];
  keywords: Keyword[];
  hard: HardConstraint[];
  signals: string[];
  injectionWarnings: string[];
}

export interface Gap {
  requirement: string;
  suggestion: string;
  /** missing / weak / llm */
  kind: string;
}

export interface Stats {
  totalBullets: number;
  budget: number;
  includedItems: number;
  omittedItems: number;
  detailedItems: number;
  briefItems: number;
  keywordsMatched: number;
  keywordsTotal: number;
  requirementsCovered: number;
  requirementsTotal: number;
}

export interface LlmMeta {
  provider: string;
  model: string;
  latencyMs: number;
  inputTokens: number | null;
  outputTokens: number | null;
  repaired: boolean;
  rejectedBullets: number;
  warnings: string[];
}

export interface GenerateResult {
  engine: string;
  engineLabel: string;
  fallbackReason: string | null;
  matchScore: number;
  analysis: JdAnalysis;
  resume: TailoredResume;
  gaps: Gap[];
  notes: string[];
  warnings: string[];
  stats: Stats;
  llm: LlmMeta | null;
}

// ───────────── 设置 ─────────────

export interface Subscription {
  id: string;
  provider: string;
  name: string;
  baseUrl: string;
  model: string;
  hasKey: boolean;
  keyHint: string;
}

export interface Settings {
  engine: string;
  subscriptions: Subscription[];
  activeSubscription: string | null;
  budget: number;
  keepAllWork: boolean;
  maxProjects: number;
  educationFirst: boolean;
  showSummary: boolean;
  disabledSkills: string[];
  customRules: string;
}

export interface ProviderDef {
  id: string;
  name: string;
  group: string;
  protocol: string;
  baseUrl: string;
  defaultModel: string;
  models: string[];
  docsUrl: string;
  needsKey: boolean;
  note: string;
}

export interface SkillInfo {
  id: string;
  name: string;
  description: string;
  stage: string;
  mandatory: boolean;
  enabled: boolean;
}

export interface SampleJd {
  title: string;
  text: string;
}

export interface Bootstrap {
  profile: Profile;
  settings: Settings;
  providers: ProviderDef[];
  skills: SkillInfo[];
  paths: { dataDir: string; profileFile: string; settingsFile: string };
  samples: SampleJd[];
  warning: string | null;
  resumeCss: string;
}

export interface SubscriptionInput {
  id?: string;
  provider: string;
  name: string;
  baseUrl: string;
  model: string;
  apiKey?: string;
}

export interface TestResult {
  ok: boolean;
  message: string;
  latencyMs: number;
  models: string[];
}

export interface GenerateOptions {
  engine: string;
  forceInclude: string[];
  forceExclude: string[];
}

export interface ExportPayload {
  format: 'html' | 'markdown' | 'json';
  resume: TailoredResume;
  highlight: boolean;
  title: string;
  path: string;
}

// ───────────── 用户在预览中的手动调整 ─────────────

export interface BulletOverride {
  text?: string;
  included?: boolean;
}

export type Overrides = Record<string, BulletOverride>;
