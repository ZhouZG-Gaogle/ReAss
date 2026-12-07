import { useState } from 'react';
import { Button, Card, Flex, Progress, Space, Tag, Typography } from 'antd';
import { CheckOutlined, CloseOutlined, EyeOutlined, ReloadOutlined } from '@ant-design/icons';
import type { GenerateResult, TailoredItem } from '../types';
import { detailInfo } from '../utils';

const { Text } = Typography;

interface Props {
  result: GenerateResult;
  forceInclude: string[];
  forceExclude: string[];
  onForceChange: (include: string[], exclude: string[]) => void;
  onApply: () => void;
  generating: boolean;
}

/** 展示每段经历的评分与详略级别，并允许手动强制保留或排除后重新生成。 */
export function SelectionView({ result, forceInclude, forceExclude, onForceChange, onApply, generating }: Props) {
  const [expanded, setExpanded] = useState<string | null>(null);
  const all: TailoredItem[] = [...result.resume.work, ...result.resume.projects];
  const pending = forceInclude.length + forceExclude.length;

  const setForce = (id: string, mode: 'include' | 'exclude' | 'auto') => {
    const inc = forceInclude.filter((x) => x !== id);
    const exc = forceExclude.filter((x) => x !== id);
    if (mode === 'include') inc.push(id);
    if (mode === 'exclude') exc.push(id);
    onForceChange(inc, exc);
  };

  const renderCard = (item: TailoredItem) => {
    const d = detailInfo(item.detail);
    const forcedIn = forceInclude.includes(item.id);
    const forcedOut = forceExclude.includes(item.id);
    const pct = Math.round(item.relevance * 100);
    return (
      <Card size="small" key={item.id} className={`sel-card${item.included ? '' : ' omitted'}`}>
        <Flex justify="space-between" align="center" gap={8} wrap>
          <Space size={6} wrap>
            <Tag color={d.color}>{d.label}</Tag>
            <Text strong>{item.subtitle}</Text>
            {item.title && <Text type="secondary">{item.title}</Text>}
          </Space>
          <Space size={6}>
            <Text type="secondary">相关度</Text>
            <Progress percent={pct} size="small" showInfo={false} style={{ width: 110 }} />
            <Text style={{ width: 38 }}>{pct}%</Text>
          </Space>
        </Flex>
        <div className="sel-reason">
          {item.reason}
          {item.included ? ` · ${item.bullets.length} 条要点` : ''}
        </div>
        <Space size={8} wrap>
          <Button
            size="small"
            type={forcedIn ? 'primary' : 'default'}
            icon={<CheckOutlined />}
            onClick={() => setForce(item.id, forcedIn ? 'auto' : 'include')}
          >
            {forcedIn ? '已强制保留' : '强制保留'}
          </Button>
          <Button
            size="small"
            danger={forcedOut}
            type={forcedOut ? 'primary' : 'default'}
            icon={<CloseOutlined />}
            onClick={() => setForce(item.id, forcedOut ? 'auto' : 'exclude')}
          >
            {forcedOut ? '已强制排除' : '排除'}
          </Button>
          {item.bullets.length > 0 && (
            <Button
              size="small"
              type="text"
              icon={<EyeOutlined />}
              onClick={() => setExpanded(expanded === item.id ? null : item.id)}
            >
              {expanded === item.id ? '收起要点' : '查看要点'}
            </Button>
          )}
        </Space>
        {expanded === item.id && (
          <ul className="sel-bullets">
            {item.bullets.map((b) => (
              <li key={b.id}>
                {b.text}
                {b.matched.length > 0 && (
                  <Space size={4} wrap style={{ marginLeft: 6 }}>
                    {b.matched.map((m) => (
                      <Tag key={m} color="gold">
                        {m}
                      </Tag>
                    ))}
                  </Space>
                )}
              </li>
            ))}
          </ul>
        )}
      </Card>
    );
  };

  return (
    <Space direction="vertical" size={12} style={{ width: '100%' }}>
      <Card size="small">
        <Flex justify="space-between" align="center" gap={12} wrap>
          <div>
            <Text strong>详略与取舍</Text>
            <div className="hint-text">
              助手按相关度分配要点：重点经历展开 4–5 条，常规 2–3 条，相关度低的只保留一行，不相关的项目直接省略。
            </div>
          </div>
          <Button
            type="primary"
            icon={<ReloadOutlined />}
            loading={generating}
            disabled={pending === 0}
            onClick={onApply}
          >
            应用手动调整并重新生成{pending > 0 ? `（${pending}）` : ''}
          </Button>
        </Flex>
      </Card>

      <div className="sel-group-title">工作经历（按时间倒序）</div>
      {result.resume.work.map(renderCard)}

      {result.resume.projects.length > 0 && (
        <>
          <div className="sel-group-title">项目经历（按相关度排序）</div>
          {result.resume.projects.map(renderCard)}
        </>
      )}
    </Space>
  );
}
