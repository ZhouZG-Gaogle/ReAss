import { useCallback, useEffect, useMemo, useState } from 'react';
import { App as AntdApp, Result, Spin, Splitter } from 'antd';
import { open, save } from '@tauri-apps/plugin-dialog';
import { api } from './api';
import { HeaderBar } from './components/HeaderBar';
import { JdPanel } from './components/JdPanel';
import { PreviewPane } from './components/PreviewPane';
import { ProfileDrawer } from './components/ProfileDrawer';
import { ResumeSheet } from './components/ResumeSheet';
import { SettingsDrawer } from './components/SettingsDrawer';
import { SkillsDrawer } from './components/SkillsDrawer';
import type { Bootstrap, GenerateResult, Overrides, Profile, Settings } from './types';
import { applyOverrides, loadLocal, safeFileName, saveLocal } from './utils';

const JD_KEY = 'resume-assistant.jd';
const JD_TITLE_KEY = 'resume-assistant.jdTitle';

function injectResumeCss(css: string) {
  const id = 'resume-sheet-css';
  let el = document.getElementById(id) as HTMLStyleElement | null;
  if (!el) {
    el = document.createElement('style');
    el.id = id;
    document.head.appendChild(el);
  }
  el.textContent = css;
}

export default function Workspace() {
  const { message } = AntdApp.useApp();
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [bootError, setBootError] = useState<string | null>(null);
  const [profile, setProfile] = useState<Profile | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);

  const [jd, setJd] = useState(() => loadLocal(JD_KEY));
  const [jdTitle, setJdTitle] = useState(() => loadLocal(JD_TITLE_KEY));
  const [engine, setEngine] = useState('auto');
  const [result, setResult] = useState<GenerateResult | null>(null);
  const [generating, setGenerating] = useState(false);
  const [stale, setStale] = useState(false);

  const [overrides, setOverrides] = useState<Overrides>({});
  const [forceInclude, setForceInclude] = useState<string[]>([]);
  const [forceExclude, setForceExclude] = useState<string[]>([]);
  const [highlight, setHighlight] = useState(true);

  const [profileOpen, setProfileOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [skillsOpen, setSkillsOpen] = useState(false);
  const [savingProfile, setSavingProfile] = useState(false);

  useEffect(() => {
    api
      .bootstrap()
      .then((b) => {
        setBoot(b);
        setProfile(b.profile);
        setSettings(b.settings);
        setEngine(b.settings.engine);
        injectResumeCss(b.resumeCss);
        if (b.warning) message.warning(b.warning);
      })
      .catch((e) => setBootError(String(e)));
  }, [message]);

  useEffect(() => saveLocal(JD_KEY, jd), [jd]);
  useEffect(() => saveLocal(JD_TITLE_KEY, jdTitle), [jdTitle]);
  useEffect(() => {
    if (settings) setEngine(settings.engine);
  }, [settings?.engine]);

  const effective = useMemo(() => (result ? applyOverrides(result.resume, overrides) : null), [result, overrides]);

  const activeSub = settings?.subscriptions.find((s) => s.id === settings.activeSubscription) ?? null;
  const activeProvider = boot?.providers.find((p) => p.id === activeSub?.provider);
  const engineReady = !!activeSub && !!activeSub.model && (activeSub.hasKey || activeProvider?.needsKey === false);
  const engineLabel = engineReady ? `${activeProvider?.name ?? activeSub?.provider} · ${activeSub?.model}` : '离线规则模式';
  const engineHint = engineReady
    ? `当前订阅：${activeProvider?.name ?? activeSub?.provider} · ${activeSub?.model}。生成时优先使用大模型，失败时自动回退到离线规则。`
    : '尚未配置可用的大模型订阅，将使用离线规则模式。';

  const runGenerate = useCallback(async () => {
    if (!jd.trim()) {
      message.warning('请先粘贴岗位 JD');
      return;
    }
    setGenerating(true);
    try {
      const r = await api.generate(jd, { engine, forceInclude, forceExclude });
      setResult(r);
      setOverrides({});
      setStale(false);
      if (r.engine === 'llm') message.success('已用大模型生成针对性简历');
      else if (r.fallbackReason) message.warning(r.fallbackReason);
      else message.success('已用离线规则生成针对性简历');
    } catch (e) {
      message.error(String(e));
    } finally {
      setGenerating(false);
    }
  }, [jd, engine, forceInclude, forceExclude, message]);

  const handleOverride = useCallback(
    (id: string, patch: { text?: string; included?: boolean } | null) => {
      setOverrides((prev) => {
        const next = { ...prev };
        if (patch === null) delete next[id];
        else next[id] = { ...next[id], ...patch };
        return next;
      });
    },
    [],
  );

  const handleForceChange = useCallback((inc: string[], exc: string[]) => {
    setForceInclude(inc);
    setForceExclude(exc);
  }, []);

  const handleSaveProfile = useCallback(
    async (p: Profile) => {
      setSavingProfile(true);
      try {
        const saved = await api.saveProfile(p);
        setProfile(saved);
        if (result) setStale(true);
        message.success('经历库已保存');
      } catch (e) {
        message.error(String(e));
        throw e;
      } finally {
        setSavingProfile(false);
      }
    },
    [result, message],
  );

  const handleImportProfile = useCallback(async () => {
    try {
      const picked = await open({ multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] });
      if (!picked || Array.isArray(picked)) return;
      const p = await api.importProfile(picked);
      setProfile(p);
      if (result) setStale(true);
      message.success('经历库已导入');
    } catch (e) {
      message.error(String(e));
    }
  }, [result, message]);

  const handleExportProfile = useCallback(async () => {
    try {
      const path = await save({ defaultPath: 'profile.json', filters: [{ name: 'JSON', extensions: ['json'] }] });
      if (!path) return;
      await api.exportProfile(path);
      message.success(`已导出到 ${path}`);
    } catch (e) {
      message.error(String(e));
    }
  }, [message]);

  const handleExport = useCallback(
    async (format: 'html' | 'markdown' | 'json') => {
      if (!result || !effective) return;
      const ext = format === 'html' ? 'html' : format === 'markdown' ? 'md' : 'json';
      const base = safeFileName(jdTitle || result.analysis.title || `${profile?.basics.name ?? ''}简历`);
      try {
        const path = await save({
          defaultPath: `${base}-针对性简历.${ext}`,
          filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
        });
        if (!path) return;
        await api.exportResume({
          format,
          resume: effective,
          highlight: format === 'html' && highlight,
          title: `${base} - 简历`,
          path,
        });
        message.success(`已导出到 ${path}`);
      } catch (e) {
        message.error(`导出失败：${String(e)}`);
      }
    },
    [result, effective, jdTitle, profile, highlight, message],
  );

  if (bootError) {
    return <Result status="error" title="启动失败" subTitle={bootError} />;
  }
  if (!boot || !profile || !settings) {
    return (
      <div className="boot-loading">
        <Spin size="large" />
        <div className="boot-text">正在加载经历库…</div>
      </div>
    );
  }

  return (
    <>
      <div className="app-layout">
        <HeaderBar
          engineLabel={engineLabel}
          engineKind={engineReady ? 'llm' : 'offline'}
          isSample={profile.isSample}
          onOpenProfile={() => setProfileOpen(true)}
          onOpenSkills={() => setSkillsOpen(true)}
          onOpenSettings={() => setSettingsOpen(true)}
        />
        <Splitter className="app-splitter" orientation="horizontal">
          <Splitter.Panel defaultSize="58%" min="42%" max="72%">
            <PreviewPane
              result={result}
              effective={effective}
              overrides={overrides}
              onOverride={handleOverride}
              onResetOverrides={() => setOverrides({})}
              highlight={highlight}
              onHighlightChange={setHighlight}
              onExport={handleExport}
              onPrint={() => window.print()}
              onRegenerate={runGenerate}
              generating={generating}
              stale={stale}
              forceInclude={forceInclude}
              forceExclude={forceExclude}
              onForceChange={handleForceChange}
            />
          </Splitter.Panel>
          <Splitter.Panel>
            <JdPanel
              jd={jd}
              jdTitle={jdTitle}
              onJdChange={setJd}
              onJdTitleChange={setJdTitle}
              engine={engine}
              onEngineChange={setEngine}
              onGenerate={runGenerate}
              generating={generating}
              result={result}
              samples={boot.samples}
              engineHint={engineHint}
              engineReady={engineReady}
              onOpenSettings={() => setSettingsOpen(true)}
              onOpenProfile={() => setProfileOpen(true)}
              isSampleProfile={profile.isSample}
            />
          </Splitter.Panel>
        </Splitter>
      </div>

      {/* 打印专用：只输出干净的简历，不带任何界面元素。 */}
      {effective && (
        <div className="print-only">
          <ResumeSheet resume={effective} overrides={{}} highlight={false} interactive={false} />
        </div>
      )}

      <ProfileDrawer
        open={profileOpen}
        profile={profile}
        onClose={() => setProfileOpen(false)}
        onSave={handleSaveProfile}
        onImport={handleImportProfile}
        onExport={handleExportProfile}
        saving={savingProfile}
        profileFile={boot.paths.profileFile}
      />
      <SettingsDrawer
        open={settingsOpen}
        settings={settings}
        providers={boot.providers}
        paths={boot.paths}
        onClose={() => setSettingsOpen(false)}
        onSettingsChange={setSettings}
      />
      <SkillsDrawer
        open={skillsOpen}
        skills={boot.skills}
        settings={settings}
        onClose={() => setSkillsOpen(false)}
        onSettingsChange={setSettings}
      />
    </>
  );
}
