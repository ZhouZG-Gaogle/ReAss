import { Alert, Card, Progress, Space, Tag, Tooltip, Typography } from 'antd';
import { CheckCircleFilled, CloseCircleFilled } from '@ant-design/icons';
import type { GenerateResult } from '../types';
import { kindInfo, scoreColor } from '../utils';

const { Text } = Typography;

export function AnalysisView({ result }: { result: GenerateResult }) {
  const { analysis, gaps, matchScore } = result;
  const covered = analysis.requirements.filter((r) => r.covered).length;
  const matched = analysis.keywords.filter((k) => k.matched).length;

  return (
    <Space direction="vertical" size={12} style={{ width: '100%' }}>
      <Card size="small" title="硬性条件">
        {analysis.hard.length === 0 ? (
          <Text type="secondary">JD 中没有发现可以自动校验的硬性条件</Text>
        ) : (
          <Space direction="vertical" size={6} style={{ width: '100%' }}>
            {analysis.hard.map((h) => (
              <div className="hard-row" key={h.label}>
                {h.met ? (
                  <CheckCircleFilled style={{ color: '#52c41a' }} />
                ) : (
                  <CloseCircleFilled style={{ color: '#ff4d4f' }} />
                )}
                <Text strong>{h.label}</Text>
                <Text>要求 {h.required}</Text>
                <Text type="secondary">当前 {h.actual}</Text>
                {!h.met && <Tag color="error">不满足</Tag>}
              </div>
            ))}
          </Space>
        )}
      </Card>

      <Card size="small" title={`岗位要求覆盖（${covered}/${analysis.requirements.length}）`}>
        {analysis.requirements.length === 0 ? (
          <Text type="secondary">没有解析出明确的岗位要求</Text>
        ) : (
          <div className="req-list">
            {analysis.requirements.map((r) => {
              const k = kindInfo(r.kind);
              const pct = Math.round(r.coverage * 100);
              return (
                <div className="req-row" key={r.id}>
                  <Tag color={k.color}>{k.label}</Tag>
                  <div className="req-main">
                    <div className="req-text">{r.text}</div>
                    {r.evidence && (
                      <div className="req-evidence">
                        证据：{r.evidence.itemTitle}
                        {r.evidence.snippet ? ` — ${r.evidence.snippet}` : ''}
                      </div>
                    )}
                  </div>
                  <Tooltip title={`覆盖度 ${pct}%`}>
                    <Progress
                      percent={pct}
                      size="small"
                      style={{ width: 96 }}
                      strokeColor={r.covered ? '#52c41a' : '#faad14'}
                    />
                  </Tooltip>
                </div>
              );
            })}
          </div>
        )}
      </Card>

      <Card
        size="small"
        title={`关键词命中（${matched}/${analysis.keywords.length}）`}
        extra={<Text type="secondary">绿色：经历库中能找到；橙色：未找到</Text>}
      >
        {analysis.keywords.length === 0 ? (
          <Text type="secondary">没有提取到关键词</Text>
        ) : (
          <Space size={[6, 6]} wrap>
            {analysis.keywords.map((k) => (
              <Tooltip
                key={k.key}
                title={k.matched ? `出现在：${k.matchedIn.join('、')}` : '经历库中没有出现该词'}
              >
                <Tag color={k.matched ? 'success' : 'warning'}>{k.term}</Tag>
              </Tooltip>
            ))}
          </Space>
        )}
      </Card>

      {gaps.length > 0 && (
        <Card size="small" title="缺口与建议">
          <Space direction="vertical" size={8} style={{ width: '100%' }}>
            {gaps.map((g, i) => (
              <Alert
                key={i}
                type={g.kind === 'missing' ? 'warning' : 'info'}
                showIcon
                title={g.requirement}
                description={g.suggestion}
              />
            ))}
          </Space>
        </Card>
      )}

      {analysis.signals.length > 0 && (
        <Card size="small" title="岗位信号">
          <Space size={[6, 6]} wrap>
            {analysis.signals.map((s) => (
              <Tag key={s} color="geekblue">
                {s}
              </Tag>
            ))}
          </Space>
          <div className="hint-text" style={{ marginTop: 8 }}>
            匹配度 {matchScore} 分 = 岗位要求覆盖（70%）+ 关键词命中（30%），硬性条件不满足会扣分。
            <span style={{ color: scoreColor(matchScore) }}> 颜色随分数变化。</span>
          </div>
        </Card>
      )}
    </Space>
  );
}
