import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  App as AntdApp,
  AutoComplete,
  Button,
  Card,
  Col,
  Divider,
  Drawer,
  Empty,
  Form,
  Input,
  InputNumber,
  List,
  Popconfirm,
  Row,
  Segmented,
  Select,
  Slider,
  Space,
  Switch,
  Tag,
  Typography,
} from 'antd';
import { DeleteOutlined, EditOutlined, PlusOutlined, SyncOutlined } from '@ant-design/icons';
import { api } from '../api';
import type { ProviderDef, Settings, Subscription, SubscriptionInput, TestResult } from '../types';

const { Text } = Typography;

interface Props {
  open: boolean;
  settings: Settings;
  providers: ProviderDef[];
  paths: { dataDir: string; profileFile: string; settingsFile: string };
  onClose: () => void;
  onSettingsChange: (s: Settings) => void;
}

interface StrategyForm {
  engine: string;
  budget: number;
  maxProjects: number;
  keepAllWork: boolean;
  educationFirst: boolean;
  showSummary: boolean;
}

/** 从厂商返回的模型列表里挑一个适合对话的模型。 */
function pickChatModel(models: string[]): string | undefined {
  const excluded = /embed|tts|whisper|image|audio|rerank|moderation|vision|ocr/i;
  const candidates = models.filter((m) => !excluded.test(m));
  if (candidates.length === 0) return undefined;
  const preferred = candidates.find((m) => /chat|plus|pro|max|turbo|latest/i.test(m));
  return preferred ?? candidates[0];
}

export function SettingsDrawer({ open, settings, providers, paths, onClose, onSettingsChange }: Props) {
  const { message } = AntdApp.useApp();
  const [form] = Form.useForm<StrategyForm>();
  const [draft, setDraft] = useState<SubscriptionInput | null>(null);
  const [modelOptions, setModelOptions] = useState<string[]>([]);
  const [testing, setTesting] = useState(false);
  const [loadingModels, setLoadingModels] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testResult, setTestResult] = useState<TestResult | null>(null);

  useEffect(() => {
    if (!open) return;
    form.setFieldsValue({
      engine: settings.engine,
      budget: settings.budget,
      maxProjects: settings.maxProjects,
      keepAllWork: settings.keepAllWork,
      educationFirst: settings.educationFirst,
      showSummary: settings.showSummary,
    });
    setDraft(null);
    setTestResult(null);
  }, [open, settings, form]);

  const budget = Form.useWatch('budget', form) ?? settings.budget;

  const groups = useMemo(
    () =>
      [
        { label: '国内厂商', items: providers.filter((p) => p.group === 'domestic') },
        { label: '国际厂商', items: providers.filter((p) => p.group === 'international') },
        { label: '本地与自定义', items: providers.filter((p) => p.group === 'local') },
      ]
        .filter((g) => g.items.length > 0)
        .map((g) => ({ label: g.label, options: g.items.map((p) => ({ label: p.name, value: p.id })) })),
    [providers],
  );

  const providerOf = (id: string) => providers.find((p) => p.id === id);
  const draftProvider = draft ? providerOf(draft.provider) : undefined;
  const existing: Subscription | undefined = draft?.id
    ? settings.subscriptions.find((s) => s.id === draft.id)
    : undefined;

  const startNew = () => {
    const def = providers[0];
    setDraft({ provider: def?.id ?? 'custom', name: '', baseUrl: def?.baseUrl ?? '', model: def?.defaultModel ?? '', apiKey: '' });
    setModelOptions(def?.models ?? []);
    setTestResult(null);
  };

  const startEdit = (s: Subscription) => {
    setDraft({ id: s.id, provider: s.provider, name: s.name, baseUrl: s.baseUrl, model: s.model, apiKey: '' });
    setModelOptions(providerOf(s.provider)?.models ?? []);
    setTestResult(null);
  };

  const onProviderChange = (id: string) => {
    const def = providerOf(id);
    setDraft((d) => (d ? { ...d, provider: id, baseUrl: def?.baseUrl ?? '', model: def?.defaultModel ?? '' } : d));
    setModelOptions(def?.models ?? []);
    setTestResult(null);
  };

  const save = async () => {
    if (!draft) return;
    setSaving(true);
    try {
      const s = await api.saveSubscription(draft);
      onSettingsChange(s);
      setDraft(null);
      setTestResult(null);
      message.success('订阅已保存');
    } catch (e) {
      message.error(String(e));
    } finally {
      setSaving(false);
    }
  };

  const applyModels = (models: string[]) => {
    if (models.length === 0) return;
    setModelOptions(models);
    setDraft((d) => {
      if (!d || models.includes(d.model)) return d;
      const pick = pickChatModel(models);
      return pick ? { ...d, model: pick } : d;
    });
  };

  const test = async () => {
    if (!draft) return;
    setTesting(true);
    try {
      const r = await api.testSubscription(draft);
      setTestResult(r);
      applyModels(r.models);
    } catch (e) {
      message.error(String(e));
    } finally {
      setTesting(false);
    }
  };

  const fetchModels = async () => {
    if (!draft) return;
    setLoadingModels(true);
    try {
      const models = await api.listModels(draft);
      if (models.length === 0) {
        message.info('厂商没有返回模型列表');
      } else {
        applyModels(models);
        message.success(`已获取 ${models.length} 个模型`);
      }
    } catch (e) {
      message.error(String(e));
    } finally {
      setLoadingModels(false);
    }
  };

  const remove = async (id: string) => {
    try {
      onSettingsChange(await api.deleteSubscription(id));
      message.success('订阅已删除');
    } catch (e) {
      message.error(String(e));
    }
  };

  const activate = async (id: string) => {
    try {
      onSettingsChange(await api.setActiveSubscription(id));
      message.success('已切换当前订阅');
    } catch (e) {
      message.error(String(e));
    }
  };

  const saveStrategy = async () => {
    try {
      const v = await form.validateFields();
      const s = await api.saveSettings({
        ...settings,
        engine: v.engine,
        budget: v.budget,
        keepAllWork: v.keepAllWork,
        maxProjects: v.maxProjects,
        educationFirst: v.educationFirst,
        showSummary: v.showSummary,
      });
      onSettingsChange(s);
      message.success('生成策略已保存');
    } catch (e) {
      if (e instanceof Error) message.error(e.message);
    }
  };

  return (
    <Drawer open={open} onClose={onClose} size={780} title="设置" destroyOnHidden>
      <Card
        size="small"
        title="大模型订阅"
        extra={
          <Button size="small" icon={<PlusOutlined />} onClick={startNew}>
            添加订阅
          </Button>
        }
      >
        {settings.subscriptions.length === 0 ? (
          <Empty
            image={Empty.PRESENTED_IMAGE_SIMPLE}
            description="尚未添加订阅。添加后，生成简历时会优先使用大模型；不添加也可以使用离线规则模式。"
          />
        ) : (
          <List
            size="small"
            dataSource={settings.subscriptions}
            renderItem={(s) => {
              const def = providerOf(s.provider);
              const active = s.id === settings.activeSubscription;
              return (
                <List.Item
                  actions={[
                    active ? (
                      <Tag key="active" color="green">
                        当前使用
                      </Tag>
                    ) : (
                      <Button key="use" type="link" size="small" onClick={() => activate(s.id)}>
                        设为当前
                      </Button>
                    ),
                    <Button key="edit" type="link" size="small" icon={<EditOutlined />} onClick={() => startEdit(s)}>
                      编辑
                    </Button>,
                    <Popconfirm
                      key="del"
                      title="删除这个订阅？"
                      description="已保存的 API Key 会一并删除。"
                      okText="删除"
                      cancelText="取消"
                      onConfirm={() => remove(s.id)}
                    >
                      <Button type="link" size="small" danger icon={<DeleteOutlined />}>
                        删除
                      </Button>
                    </Popconfirm>,
                  ]}
                >
                  <List.Item.Meta
                    title={
                      <Space size={6}>
                        <span>{s.name || def?.name || s.provider}</span>
                        {s.name && <Text type="secondary">{def?.name}</Text>}
                      </Space>
                    }
                    description={
                      <span>
                        {s.model || '未填写模型'} ·{' '}
                        {s.hasKey ? `已保存密钥 ${s.keyHint}` : def?.needsKey ? '未填写 API Key' : '无需密钥'}
                      </span>
                    }
                  />
                </List.Item>
              );
            }}
          />
        )}

        {draft && (
          <div className="sub-editor">
            <Divider titlePlacement="start" plain>
              {draft.id ? '编辑订阅' : '添加订阅'}
            </Divider>
            <Row gutter={12}>
              <Col span={12}>
                <div className="field-label">厂商</div>
                <Select
                  value={draft.provider}
                  options={groups}
                  onChange={onProviderChange}
                  showSearch={{ optionFilterProp: 'label' }}
                  style={{ width: '100%' }}
                />
              </Col>
              <Col span={12}>
                <div className="field-label">备注名称（可选）</div>
                <Input
                  value={draft.name}
                  onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                  placeholder="如：公司的账号 / 个人账号"
                />
              </Col>
            </Row>

            <div className="field-label">
              API Key{draftProvider?.needsKey === false ? '（可选）' : ''}
              {existing?.hasKey ? `　已保存 ${existing.keyHint}，留空则不修改` : ''}
            </div>
            <Input.Password
              value={draft.apiKey ?? ''}
              onChange={(e) => setDraft({ ...draft, apiKey: e.target.value })}
              placeholder={draftProvider?.needsKey === false ? '本地模型通常不需要' : '粘贴 API Key'}
              autoComplete="off"
            />
            <div className="field-hint">
              密钥使用 Windows DPAPI 加密后保存在本机，只允许当前系统用户解密，不会回传给界面。
              {draftProvider?.docsUrl ? (
                <a href={draftProvider.docsUrl} target="_blank" rel="noreferrer">
                  {' '}
                  获取密钥
                </a>
              ) : null}
            </div>

            <div className="field-label">接口地址（Base URL）</div>
            <Input
              value={draft.baseUrl}
              onChange={(e) => setDraft({ ...draft, baseUrl: e.target.value })}
              placeholder="https://..."
            />

            <div className="field-label">模型</div>
            <Space.Compact style={{ width: '100%' }}>
              <AutoComplete
                value={draft.model}
                options={modelOptions.map((m) => ({ value: m }))}
                onChange={(v) => setDraft({ ...draft, model: v })}
                placeholder="模型名称，可手动输入"
                style={{ flex: 1 }}
              />
              <Button icon={<SyncOutlined />} loading={loadingModels} onClick={fetchModels}>
                获取模型列表
              </Button>
            </Space.Compact>
            <div className="field-hint">
              预置的模型名可能过时，点「获取模型列表」从厂商接口拉取最新可用的模型。
              {draftProvider?.note ? ` ${draftProvider.note}` : ''}
            </div>

            {testResult && (
              <Alert
                style={{ marginTop: 12 }}
                type={testResult.ok ? 'success' : 'error'}
                showIcon
                title={testResult.message}
                description={
                  testResult.ok
                    ? `耗时 ${testResult.latencyMs} ms${testResult.models.length ? `，已获取 ${testResult.models.length} 个模型` : ''}`
                    : '请检查 API Key、接口地址与模型名称'
                }
              />
            )}

            <Space style={{ marginTop: 12 }}>
              <Button type="primary" loading={saving} onClick={save}>
                保存订阅
              </Button>
              <Button loading={testing} onClick={test}>
                测试连接
              </Button>
              <Button onClick={() => setDraft(null)}>取消</Button>
            </Space>
          </div>
        )}
      </Card>

      <Card size="small" title="生成策略" style={{ marginTop: 16 }}>
        <Form form={form} layout="vertical">
          <Form.Item label="默认引擎" name="engine">
            <Segmented
              block
              options={[
                { label: '自动（优先大模型）', value: 'auto' },
                { label: '仅大模型', value: 'llm' },
                { label: '仅离线规则', value: 'offline' },
              ]}
            />
          </Form.Item>
          <Form.Item label={`全文要点预算：${budget} 条`} name="budget">
            <Slider min={8} max={30} step={1} marks={{ 12: '一页', 16: '标准', 24: '两页' }} />
          </Form.Item>
          <Row gutter={16}>
            <Col span={10}>
              <Form.Item label="最多保留项目数" name="maxProjects">
                <InputNumber min={0} max={8} style={{ width: '100%' }} />
              </Form.Item>
            </Col>
            <Col span={14}>
              <Form.Item name="keepAllWork" valuePropName="checked" label="保留全部工作经历">
                <Switch />
              </Form.Item>
            </Col>
          </Row>
          <Row gutter={16}>
            <Col span={10}>
              <Form.Item name="educationFirst" valuePropName="checked" label="教育背景置顶">
                <Switch />
              </Form.Item>
            </Col>
            <Col span={14}>
              <Form.Item name="showSummary" valuePropName="checked" label="显示「个人总结」">
                <Switch />
              </Form.Item>
            </Col>
          </Row>
          <div className="field-hint" style={{ marginBottom: 12 }}>
            要点预算决定简历篇幅：预算优先分给与 JD 最相关的经历。关闭「保留全部工作经历」后，不相关的工作经历会被直接省略（可能出现履历空档）。
          </div>
          <Button type="primary" onClick={saveStrategy}>
            保存策略
          </Button>
        </Form>
        <div className="field-hint" style={{ marginTop: 16 }}>
          数据目录：{paths.dataDir}
        </div>
      </Card>
    </Drawer>
  );
}
