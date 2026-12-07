import { Badge, Button, Space, Tag, Tooltip } from 'antd';
import {
  DatabaseOutlined,
  ExperimentOutlined,
  FileTextOutlined,
  RobotOutlined,
  SafetyCertificateOutlined,
  SettingOutlined,
} from '@ant-design/icons';

interface Props {
  engineLabel: string;
  engineKind: 'llm' | 'offline';
  isSample: boolean;
  onOpenProfile: () => void;
  onOpenSkills: () => void;
  onOpenSettings: () => void;
}

export function HeaderBar({ engineLabel, engineKind, isSample, onOpenProfile, onOpenSkills, onOpenSettings }: Props) {
  return (
    <header className="app-header">
      <div className="brand">
        <FileTextOutlined className="brand-icon" />
        <span className="brand-name">简历助手</span>
        <span className="brand-sub">按 JD 匹配经历 · 详略排版 · 重点突出</span>
      </div>
      <Space size={8}>
        <Tooltip
          title={
            engineKind === 'llm'
              ? '生成时优先使用大模型，失败时自动回退到离线规则'
              : '未配置大模型订阅，使用离线规则匹配'
          }
        >
          <Tag
            color={engineKind === 'llm' ? 'blue' : 'default'}
            icon={engineKind === 'llm' ? <RobotOutlined /> : <ExperimentOutlined />}
          >
            {engineLabel}
          </Tag>
        </Tooltip>
        <Badge dot={isSample} offset={[-4, 4]}>
          <Button icon={<DatabaseOutlined />} onClick={onOpenProfile}>
            经历库
          </Button>
        </Badge>
        <Button icon={<SafetyCertificateOutlined />} onClick={onOpenSkills}>
          技能
        </Button>
        <Button icon={<SettingOutlined />} onClick={onOpenSettings}>
          设置
        </Button>
      </Space>
    </header>
  );
}
