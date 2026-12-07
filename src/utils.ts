import type { BulletOverride, Overrides, TailoredResume } from './types';

/** 把文本按命中的关键词切成片段，mark=true 的片段在界面上高亮。 */
export function highlightParts(text: string, terms: string[]): { text: string; mark: boolean }[] {
  const chars = Array.from(text);
  const lower = chars.map((c) => c.toLowerCase());
  const marks = new Array<boolean>(chars.length).fill(false);
  for (const term of terms) {
    const t = Array.from(term.toLowerCase());
    if (t.length === 0 || t.length > chars.length) continue;
    for (let i = 0; i <= chars.length - t.length; i++) {
      let ok = true;
      for (let j = 0; j < t.length; j++) {
        if (lower[i + j] !== t[j]) {
          ok = false;
          break;
        }
      }
      if (ok) {
        for (let j = 0; j < t.length; j++) marks[i + j] = true;
      }
    }
  }
  const parts: { text: string; mark: boolean }[] = [];
  let cur = '';
  let curMark = false;
  for (let i = 0; i < chars.length; i++) {
    if (cur === '') {
      cur = chars[i];
      curMark = marks[i];
    } else if (marks[i] === curMark) {
      cur += chars[i];
    } else {
      parts.push({ text: cur, mark: curMark });
      cur = chars[i];
      curMark = marks[i];
    }
  }
  if (cur) parts.push({ text: cur, mark: curMark });
  return parts;
}

const YM = /((?:19|20)\d{2})\s*[-./年]?\s*(\d{1,2})?/;

function normDate(s: string): string {
  const t = (s ?? '').trim();
  if (!t) return '';
  const m = YM.exec(t);
  if (!m) return t;
  const mo = m[2] ? parseInt(m[2], 10) : 0;
  return mo >= 1 && mo <= 12 ? `${m[1]}.${String(mo).padStart(2, '0')}` : m[1];
}

function isCurrent(end: string): boolean {
  const t = (end ?? '').trim().toLowerCase();
  return !t || ['至今', '现在', '目前', '在职', 'present', 'current', 'now'].some((k) => t.includes(k));
}

/** 与后端 format_period 保持一致："2022.09——2025.06"。 */
export function formatPeriod(start: string, end: string): string {
  const s = normDate(start);
  const e = isCurrent(end) ? '至今' : normDate(end);
  if (!s && !e) return '';
  if (!s) return e;
  if (!e) return s;
  return `${s}——${e}`;
}

export function detailInfo(detail: string): { label: string; color: string } {
  switch (detail) {
    case 'detailed':
      return { label: '重点详述', color: 'blue' };
    case 'normal':
      return { label: '常规', color: 'cyan' };
    case 'brief':
      return { label: '一行带过', color: 'default' };
    default:
      return { label: '已省略', color: 'warning' };
  }
}

export function kindInfo(kind: string): { label: string; color: string } {
  switch (kind) {
    case 'duty':
      return { label: '职责', color: 'blue' };
    case 'must':
      return { label: '必备', color: 'purple' };
    case 'nice':
      return { label: '加分', color: 'default' };
    default:
      return { label: '其他', color: 'default' };
  }
}

export function stageInfo(stage: string): { label: string; color: string } {
  switch (stage) {
    case 'analyze':
      return { label: '解析', color: 'geekblue' };
    case 'select':
      return { label: '筛选', color: 'cyan' };
    case 'write':
      return { label: '写作', color: 'green' };
    default:
      return { label: '校验', color: 'red' };
  }
}

export function scoreColor(score: number): string {
  if (score >= 75) return '#52c41a';
  if (score >= 50) return '#1677ff';
  if (score >= 30) return '#faad14';
  return '#ff4d4f';
}

export function safeFileName(s: string): string {
  return (s || '简历').replace(/[\\/:*?"<>|]/g, '_').trim() || '简历';
}

/** 应用用户在预览里的手动调整，得到最终用于导出的简历。 */
export function applyOverrides(resume: TailoredResume, overrides: Overrides): TailoredResume {
  const patch = (b: TailoredResume['work'][number]['bullets'][number]) => {
    const ov = overrides[b.id];
    return ov?.text !== undefined ? { ...b, text: ov.text } : b;
  };
  const keep = (b: { id: string }) => overrides[b.id]?.included !== false;
  return {
    ...resume,
    work: resume.work.map((it) => ({ ...it, bullets: it.bullets.filter(keep).map(patch) })),
    projects: resume.projects.map((it) => ({ ...it, bullets: it.bullets.filter(keep).map(patch) })),
  };
}

export function overrideCount(overrides: Overrides): number {
  return Object.values(overrides).filter((o: BulletOverride) => o.text !== undefined || o.included === false).length;
}

export function loadLocal(key: string): string {
  try {
    return localStorage.getItem(key) ?? '';
  } catch {
    return '';
  }
}

export function saveLocal(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // 本地存储不可用时忽略：只影响草稿恢复，不影响功能。
  }
}
