import { useState, type ReactNode } from 'react';
import { Button, Input, Popover, Space, Switch, Tag } from 'antd';
import { RollbackOutlined, WarningOutlined } from '@ant-design/icons';
import type { BulletOverride, TailoredBullet } from '../types';

interface Props {
  bullet: TailoredBullet;
  override?: BulletOverride;
  onOverride: (patch: { text?: string; included?: boolean } | null) => void;
  children: ReactNode;
}

/** 点击要点后弹出的详情：原始经历、命中关键词、校验提示，以及手动改写/移除。 */
export function BulletPopover({ bullet, override, onOverride, children }: Props) {
  const [open, setOpen] = useState(false);
  const text = override?.text ?? bullet.text;
  const included = override?.included !== false;
  const changed = override?.text !== undefined && override.text !== bullet.text;

  const content = (
    <div className="bullet-pop">
      <div className="pop-label">原始经历（{bullet.sourceIds.join('、')}）</div>
      {bullet.sourceTexts.map((t, i) => (
        <div className="pop-source" key={i}>
          {t}
        </div>
      ))}

      <div className="pop-label">当前文案</div>
      <Input.TextArea
        value={text}
        autoSize={{ minRows: 2, maxRows: 6 }}
        onChange={(e) => onOverride({ text: e.target.value })}
      />

      <Space className="pop-row" size={8} wrap>
        <Switch size="small" checked={included} onChange={(v) => onOverride({ included: v })} />
        <span>保留在简历中</span>
        <Button
          size="small"
          icon={<RollbackOutlined />}
          disabled={!changed && included}
          onClick={() => onOverride(null)}
        >
          恢复原文
        </Button>
      </Space>

      <Space className="pop-row" size={[4, 4]} wrap>
        <Tag color={bullet.origin === 'llm' ? 'blue' : 'default'}>
          {bullet.origin === 'llm' ? '大模型改写' : '原文'}
        </Tag>
        {bullet.matched.map((m) => (
          <Tag key={m} color="gold">
            {m}
          </Tag>
        ))}
      </Space>

      {bullet.warnings.length > 0 && (
        <div className="pop-warn">
          <WarningOutlined /> {bullet.warnings.join('；')}
        </div>
      )}
    </div>
  );

  return (
    <Popover open={open} onOpenChange={setOpen} trigger="click" placement="rightTop" title="要点详情" content={content}>
      {children}
    </Popover>
  );
}
