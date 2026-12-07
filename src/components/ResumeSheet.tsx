import { Fragment, type ReactNode } from 'react';
import type { BulletOverride, Overrides, TailoredItem, TailoredResume } from '../types';
import { formatPeriod, highlightParts } from '../utils';
import { BulletPopover } from './BulletPopover';

const SECTION_TITLES: Record<string, string> = {
  summary: '个人总结',
  work: '工作经历',
  projects: '项目经历',
  skills: '专业技能',
  education: '教育背景',
  extras: '职称技能',
};

interface Props {
  resume: TailoredResume;
  overrides: Overrides;
  /** 高亮命中的关键词、标出重点经历。 */
  highlight: boolean;
  /** 是否允许点击要点查看来源并编辑。打印/导出时为 false。 */
  interactive: boolean;
  onOverride?: (bulletId: string, patch: { text?: string; included?: boolean } | null) => void;
}

function BulletText({ text, matched, highlight }: { text: string; matched: string[]; highlight: boolean }) {
  if (!highlight || matched.length === 0) return <>{text}</>;
  return (
    <>
      {highlightParts(text, matched).map((p, i) =>
        p.mark ? (
          <mark key={i}>{p.text}</mark>
        ) : (
          <span key={i}>{p.text}</span>
        ),
      )}
    </>
  );
}

interface EntryProps {
  item: TailoredItem;
  overrides: Overrides;
  highlight: boolean;
  interactive: boolean;
  onOverride?: Props['onOverride'];
}

function EntryView({ item, overrides, highlight, interactive, onOverride }: EntryProps) {
  const first = item.bullets[0];
  const briefLine = item.summary || (first ? overrides[first.id]?.text ?? first.text : '');
  // 工作经历：公司 | 职位 | 时间；项目经历：项目名称 | 角色 · 所属组织 | 时间。
  const isProject = item.kind === 'project';
  return (
    <div className={`entry${item.detail === 'brief' ? ' brief' : ''}`}>
      <div className="row">
        <span className="bold">{isProject ? item.title : item.subtitle}</span>
        <span className="center bold">{isProject ? item.subtitle : item.title}</span>
        {interactive && item.detail === 'detailed' && <span className="tag">重点</span>}
        {item.period && <span className="period">{item.period}</span>}
      </div>
      {item.detail === 'brief' ? (
        briefLine && <div className="brief-line">{briefLine}</div>
      ) : (
        <>
          {item.kind === 'project' && item.summary && <div className="sub-label">项目概述：{item.summary}</div>}
          {item.bullets.length > 0 && (
            <>
              <div className="sub-label">◇主要工作：</div>
              <ul className="bullets">
                {item.bullets.map((b) => {
                  const ov: BulletOverride | undefined = overrides[b.id];
                  const excluded = ov?.included === false;
                  const text = ov?.text ?? b.text;
                  const body = <BulletText text={text} matched={b.matched} highlight={highlight} />;
                  const cls = [b.emphasized && highlight ? 'em' : '', excluded ? 'excluded' : ''].filter(Boolean).join(' ');
                  return (
                    <li key={b.id} className={cls}>
                      {interactive && onOverride ? (
                        <BulletPopover bullet={b} override={ov} onOverride={(patch) => onOverride(b.id, patch)}>
                          <span className="bullet-text">{body}</span>
                        </BulletPopover>
                      ) : (
                        <span className="bullet-text">{body}</span>
                      )}
                      {excluded && <span className="tag removed">已移除</span>}
                    </li>
                  );
                })}
              </ul>
            </>
          )}
        </>
      )}
    </div>
  );
}

export function ResumeSheet({ resume, overrides, highlight, interactive, onOverride }: Props) {
  const b = resume.basics;
  const contact: [string, string][] = [
    ['', b.customContact],
    ['电话', b.phone],
    ['邮箱', b.email],
    ['现居地', b.location],
    ['GitHub', b.github],
    ['网站', b.website],
  ]
    .map(([label, value]) => [label, (value ?? '').trim()] as [string, string])
    .filter(([, value]) => value !== '');
  const entryProps = { overrides, highlight, interactive, onOverride };

  const entriesSection = (key: string) => {
    const list = (key === 'work' ? resume.work : resume.projects).filter((i) => i.included);
    if (list.length === 0) return null;
    return (
      <section className="sec">
        <h2 className="sec-title">{SECTION_TITLES[key]}</h2>
        {list.map((it) => (
          <EntryView key={it.id} item={it} {...entryProps} />
        ))}
      </section>
    );
  };

  const sections: Record<string, ReactNode> = {
    summary: resume.summary.trim() ? (
      <section className="sec">
        <h2 className="sec-title">个人总结</h2>
        <p className="summary">{resume.summary}</p>
      </section>
    ) : null,
    work: entriesSection('work'),
    projects: entriesSection('projects'),
    skills:
      resume.skills.length > 0 ? (
        <section className="sec">
          <h2 className="sec-title">专业技能</h2>
          {resume.skills.map((g) => (
            <div className="skill-row" key={g.category}>
              <span className="skill-cat">{g.category}：</span>
              <span className="skill-items">
                {g.items.map((s, i) => (
                  <Fragment key={`${s.name}-${i}`}>
                    {i > 0 && '、'}
                    {highlight && s.matched ? <b>{s.name}</b> : s.name}
                  </Fragment>
                ))}
              </span>
            </div>
          ))}
        </section>
      ) : null,
    education:
      resume.education.length > 0 ? (
        <section className="sec">
          <h2 className="sec-title">教育背景</h2>
          {resume.education.map((e) => {
            const major = (e.major ?? '').trim();
            const degree = (e.degree ?? '').trim();
            const sub = major && degree ? `${major}（${degree}）` : major || degree;
            const period = formatPeriod(e.start, e.end);
            const extra = [e.gpa, e.honors].map((s) => (s ?? '').trim()).filter(Boolean).join('；');
            return (
              <div key={e.id || e.school}>
                <div className="row">
                  <span>{e.school}</span>
                  <span className="fill">{sub}</span>
                  {period && <span className="period">{period}</span>}
                </div>
                {extra && <div className="edu-extra">{extra}</div>}
              </div>
            );
          })}
        </section>
      ) : null,
    extras:
      resume.extras.length > 0 ? (
        <section className="sec">
          <h2 className="sec-title">职称技能</h2>
          <div className="cert-line">
            {resume.extras
              .map((x) => {
                let s = (x.title ?? '').trim();
                if ((x.detail ?? '').trim()) s += `（${x.detail.trim()}）`;
                if ((x.period ?? '').trim()) s += ` ${x.period.trim()}`;
                return s;
              })
              .join('　')}
          </div>
        </section>
      ) : null,
  };

  return (
    <main className={`sheet${interactive ? '' : ' plain'}`}>
      <header className="head">
        <div className="head-main">
          <h1 className="name">{b.name}</h1>
          {b.headline && <div className="headline">{b.headline}</div>}
          {contact.length > 0 && (
            <div className="contact">
              {contact.map(([label, value], i) => (
                <Fragment key={label || value}>
                  {i > 0 && <i>丨</i>}
                  {label && `${label}：`}
                  {value}
                </Fragment>
              ))}
            </div>
          )}
        </div>
        {b.photo?.startsWith('data:image/') && <img className="photo" src={b.photo} alt="" />}
      </header>
      {resume.sectionOrder.map((key) => (
        <Fragment key={key}>{sections[key]}</Fragment>
      ))}
    </main>
  );
}
