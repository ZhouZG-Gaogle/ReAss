import { Alert, Button, Card, Col, Divider, Empty, Flex, Input, List, Progress, Row, Segmented, Select, Space, Tag, Typography } from 'antd';
import {
  AimOutlined,
  BulbOutlined,
  ExperimentOutlined,
  RobotOutlined,
  ThunderboltOutlined,
  WarningOutlined,
} from '@ant-design/icons';
import type { GenerateResult, SampleJd } from '../types';
import { scoreColor } from '../utils';

const { Text } = Typography;

interface Props {
  jd: string;
  jdTitle: string;
  onJdChange: (v: string) => void;
  onJdTitleChange: (v: string) => void;
  engine: string;
  onEngineChange: (v: string) => void;
  onGenerate: () => void;
  generating: boolean;
  result: GenerateResult | null;
  samples: SampleJd[];
  engineHint: string;
  engineReady: boolean;
  onOpenSettings: () => void;
  onOpenProfile: () => void;
  isSampleProfile: boolean;
}

export function JdPanel({
  jd,
  jdTitle,
  onJdChange,
  onJdTitleChange,
  engine,
  onEngineChange,
  onGenerate,
  generating,
  result,
  samples,
  engineHint,
  engineReady,
  onOpenSettings,
  onOpenProfile,
  isSampleProfile,
}: Props) {
  const stats = result?.stats;
  return (
    <div className="pane jd-pane">
      <Space direction="vertical" size={12} style={{ width: '100%' }}>
        {isSampleProfile && (
          <Alert
            type="info"
            showIcon
            title="当前经历库是示例数据"
            description="请先到「经历库」替换为你自己的真实经历，生成结果才有意义。"
            action={
              <Button size="small" onClick={onOpenProfile}>
                去填写
              </Button>
            }
          />
        )}

        <Card
          size="small"
          title={
            <Space size={6}>
              <AimOutlined />
              目标岗位 JD
            </Space>
          }
          extra={
            <Space size={4}>
              <Select
                size="small"
                placeholder="填入示例 JD"
                style={{ width: 150 }}
                value={null}
                options={samples.map((s) => ({ label: s.title, value: s.title }))}
                onChange={(title) => {
                  const s = samples.find((x) => x.title === title);
                  if (s) {
                    onJdChange(s.text);
                    onJdTitleChange(s.title);
                  }
                }}
              />
              <Button size="small" type="text" disabled={!jd} onClick={() => onJdChange('')}>
                清空
              </Button>
            </Space>
          }
        >
          <Input
            placeholder="岗位名称（可选，用于导出文件命名）"
            value={jdTitle}
            onChange={(e) => onJdTitleChange(e.target.value)}
            style={{ marginBottom: 8 }}
          />
          <Input.TextArea
            value={jd}
            onChange={(e) => onJdChange(e.target.value)}
            autoSize={{ minRows: 10, maxRows: 22 }}
            placeholder={'把招聘网站上的岗位职责、任职要求、加分项完整粘贴到这里。\n\n经历库写得越全（尤其是带数字的成果），匹配越准。'}
          />

          <Divider style={{ margin: '12px 0' }} />

          <Flex justify="space-between" align="center" gap={12} wrap>
            <Segmented
              value={engine}
              onChange={(v) => onEngineChange(String(v))}
              options={[
                { label: '自动', value: 'auto' },
                { label: '大模型', value: 'llm', icon: <RobotOutlined /> },
                { label: '离线规则', value: 'offline', icon: <ExperimentOutlined /> },
              ]}
            />
            <Button
              type="primary"
              size="large"
              icon={<ThunderboltOutlined />}
              loading={generating}
              disabled={!jd.trim()}
              onClick={onGenerate}
            >
              生成针对性简历
            </Button>
          </Flex>

          <div className="hint-text" style={{ marginTop: 8 }}>
            {engineHint}
            {!engineReady && (
              <Button type="link" size="small" style={{ padding: '0 4px' }} onClick={onOpenSettings}>
                去配置
              </Button>
            )}
          </div>
        </Card>

        {result && stats ? (
          <Card
            size="small"
            title="匹配概览"
            extra={
              <Tag color={result.engine === 'llm' ? 'blue' : 'default'} icon={result.engine === 'llm' ? <RobotOutlined /> : <ExperimentOutlined />}>
                {result.engineLabel}
              </Tag>
            }
          >
            {result.fallbackReason && (
              <Alert type="warning" showIcon title={result.fallbackReason} style={{ marginBottom: 12 }} />
            )}

            <Row gutter={16} align="middle">
              <Col flex="104px">
                <Progress
                  type="circle"
                  percent={result.matchScore}
                  size={100}
                  strokeColor={scoreColor(result.matchScore)}
                  format={(p) => <span style={{ fontSize: 24, fontWeight: 600 }}>{p}</span>}
                />
              </Col>
              <Col flex="auto">
                <Space direction="vertical" size={2} style={{ width: '100%' }}>
                  <div>
                    岗位要求覆盖 <Text strong>{stats.requirementsCovered}/{stats.requirementsTotal}</Text>
                  </div>
                  <div>
                    关键词命中 <Text strong>{stats.keywordsMatched}/{stats.keywordsTotal}</Text>
                  </div>
                  <div>
                    要点 <Text strong>{stats.totalBullets}</Text> / 预算 {stats.budget} 条
                  </div>
                  <div>
                    重点详述 <Text strong>{stats.detailedItems}</Text> 段 · 一行带过 <Text strong>{stats.briefItems}</Text> 段 · 省略{' '}
                    <Text strong>{stats.omittedItems}</Text> 段
                  </div>
                </Space>
              </Col>
            </Row>

            {result.warnings.length > 0 && (
              <Alert
                style={{ marginTop: 12 }}
                type="warning"
                showIcon
                icon={<WarningOutlined />}
                title="校验提示"
                description={
                  <ul className="warn-list">
                    {result.warnings.map((w, i) => (
                      <li key={i}>{w}</li>
                    ))}
                  </ul>
                }
              />
            )}

            {result.notes.length > 0 && (
              <List
                size="small"
                style={{ marginTop: 8 }}
                header={<Text strong><BulbOutlined /> 建议</Text>}
                dataSource={result.notes}
                renderItem={(n) => <List.Item>{n}</List.Item>}
              />
            )}

            {result.llm && (
              <div className="hint-text" style={{ marginTop: 8 }}>
                {result.llm.provider} / {result.llm.model} · 耗时 {result.llm.latencyMs} ms
                {result.llm.inputTokens != null ? ` · 输入 ${result.llm.inputTokens} tokens` : ''}
                {result.llm.outputTokens != null ? ` · 输出 ${result.llm.outputTokens} tokens` : ''}
                {result.llm.repaired ? ' · 已自动修正一次格式' : ''}
                {result.llm.rejectedBullets > 0 ? ` · 拦截 ${result.llm.rejectedBullets} 条无出处要点` : ''}
              </div>
            )}
          </Card>
        ) : (
          <Card size="small">
            <Empty
              image={Empty.PRESENTED_IMAGE_SIMPLE}
              description={
                <div className="steps-text">
                  <div>1. 在「经历库」写好全部工作经历、项目、技能（越详细越好）</div>
                  <div>2. 粘贴目标岗位的 JD</div>
                  <div>3. 点击生成，助手会挑选相关经历并决定详略</div>
                </div>
              }
            />
          </Card>
        )}
      </Space>
    </div>
  );
}
