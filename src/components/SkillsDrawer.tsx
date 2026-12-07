import { useEffect, useState } from 'react';
import { Alert, App as AntdApp, Button, Divider, Drawer, Input, List, Space, Switch, Tag, Typography } from 'antd';
import { SafetyCertificateOutlined } from '@ant-design/icons';
import { api } from '../api';
import type { Settings, SkillInfo } from '../types';
import { stageInfo } from '../utils';

const { Text } = Typography;

interface Props {
  open: boolean;
  skills: SkillInfo[];
  settings: Settings;
  onClose: () => void;
  onSettingsChange: (s: Settings) => void;
}

const GUARDS = [
  '溯源：每条要点必须引用经历库中真实存在的原始要点 ID，否则丢弃。',
  '数字：要点中的每个数字都必须能在原始经历中找到，否则丢弃并回退为原文。',
  '术语：出现原始经历中没有的技术名词时给出警告。',
  '结构：公司、职位、时间等字段只取自经历库，大模型无法修改。',
  '范围：只接受规定 JSON 结构里的内容，其余输出全部忽略。',
  '注入：JD 中疑似指令注入的文本按纯数据处理，不会被执行。',
];

export function SkillsDrawer({ open, skills, settings, onClose, onSettingsChange }: Props) {
  const { message } = AntdApp.useApp();
  const [enabled, setEnabled] = useState<Record<string, boolean>>({});
  const [rules, setRules] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    const map: Record<string, boolean> = {};
    for (const s of skills) map[s.id] = s.enabled;
    setEnabled(map);
    setRules(settings.customRules);
  }, [open, skills, settings]);

  const save = async () => {
    setSaving(true);
    try {
      const disabledSkills = skills.filter((s) => !s.mandatory && !enabled[s.id]).map((s) => s.id);
      const next = await api.saveSettings({ ...settings, disabledSkills, customRules: rules });
      onSettingsChange(next);
      message.success('技能设置已保存');
    } catch (e) {
      message.error(String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Drawer
      open={open}
      onClose={onClose}
      size={700}
      title={
        <Space size={6}>
          <SafetyCertificateOutlined />
          大模型技能
        </Space>
      }
      destroyOnHidden
      extra={
        <Button type="primary" loading={saving} onClick={save}>
          保存
        </Button>
      }
    >
      <Alert
        type="info"
        showIcon
        style={{ marginBottom: 16 }}
        title="技能是写给大模型的针对性指令"
        description="生成简历时，启用的技能会组装进系统提示词，分别负责解析 JD、筛选经历、改写要点、分析缺口。标为「核心」的技能不可关闭。"
      />

      <List
        dataSource={skills}
        renderItem={(s) => {
          const st = stageInfo(s.stage);
          return (
            <List.Item
              actions={[
                <Switch
                  key="sw"
                  size="small"
                  checked={s.mandatory || !!enabled[s.id]}
                  disabled={s.mandatory}
                  onChange={(v) => setEnabled({ ...enabled, [s.id]: v })}
                />,
              ]}
            >
              <List.Item.Meta
                title={
                  <Space size={6} wrap>
                    <span>{s.name}</span>
                    <Tag color={st.color}>{st.label}</Tag>
                    {s.mandatory && <Tag color="red">核心</Tag>}
                  </Space>
                }
                description={s.description}
              />
            </List.Item>
          );
        }}
      />

      <Divider titlePlacement="start" plain>
        用户补充约束
      </Divider>
      <Input.TextArea
        value={rules}
        onChange={(e) => setRules(e.target.value)}
        rows={4}
        maxLength={800}
        showCount
        placeholder="例如：每条要点不超过 50 字；尽量保留英文技术名词；优先展示带数字的成果。"
      />
      <div className="field-hint">补充约束不能覆盖事实约束：没有经历支撑的内容仍会被拦截。</div>

      <Divider titlePlacement="start" plain>
        程序侧核验（始终生效）
      </Divider>
      <ul className="guard-list">
        {GUARDS.map((g) => (
          <li key={g}>
            <Text>{g}</Text>
          </li>
        ))}
      </ul>
    </Drawer>
  );
}
