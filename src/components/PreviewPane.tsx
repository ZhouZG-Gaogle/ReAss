import { useEffect, useRef, useState } from 'react';
import { Alert, Button, Dropdown, Empty, Select, Space, Switch, Tabs, Tooltip } from 'antd';
import {
  DownloadOutlined,
  FileSearchOutlined,
  FileTextOutlined,
  FilterOutlined,
  HighlightOutlined,
  PrinterOutlined,
  ReloadOutlined,
} from '@ant-design/icons';
import type { GenerateResult, Overrides, TailoredResume } from '../types';
import { overrideCount } from '../utils';
import { AnalysisView } from './AnalysisView';
import { ResumeSheet } from './ResumeSheet';
import { SelectionView } from './SelectionView';

interface Props {
  result: GenerateResult | null;
  effective: TailoredResume | null;
  overrides: Overrides;
  onOverride: (bulletId: string, patch: { text?: string; included?: boolean } | null) => void;
  onResetOverrides: () => void;
  highlight: boolean;
  onHighlightChange: (v: boolean) => void;
  onExport: (format: 'html' | 'markdown' | 'json') => void;
  onPrint: () => void;
  onRegenerate: () => void;
  generating: boolean;
  stale: boolean;
  forceInclude: string[];
  forceExclude: string[];
  onForceChange: (include: string[], exclude: string[]) => void;
}

type Zoom = 'fit' | 60 | 70 | 80 | 90 | 100;

const ZOOM_OPTIONS: { label: string; value: Zoom }[] = [
  { label: '适应宽度', value: 'fit' },
  { label: '60%', value: 60 },
  { label: '70%', value: 70 },
  { label: '80%', value: 80 },
  { label: '90%', value: 90 },
  { label: '100%', value: 100 },
];

export function PreviewPane({
  result,
  effective,
  overrides,
  onOverride,
  onResetOverrides,
  highlight,
  onHighlightChange,
  onExport,
  onPrint,
  onRegenerate,
  generating,
  stale,
  forceInclude,
  forceExclude,
  onForceChange,
}: Props) {
  const [tab, setTab] = useState('preview');
  const [zoom, setZoom] = useState<Zoom>('fit');
  const [fitScale, setFitScale] = useState(1);
  const bodyRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = bodyRef.current;
    if (!el) return;
    const update = () => setFitScale(Math.min(1, Math.max(0.45, (el.clientWidth - 32) / 794)));
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const scale = zoom === 'fit' ? fitScale : zoom / 100;
  const changed = overrideCount(overrides);

  return (
    <div className="pane preview-pane">
      <div className="preview-toolbar">
        <Tabs
          size="small"
          activeKey={tab}
          onChange={setTab}
          items={[
            { key: 'preview', label: '简历预览', icon: <FileTextOutlined /> },
            { key: 'analysis', label: '匹配分析', icon: <FileSearchOutlined />, disabled: !result },
            { key: 'selection', label: '详略与取舍', icon: <FilterOutlined />, disabled: !result },
          ]}
        />
        <Space size={8}>
          {changed > 0 && (
            <Button size="small" type="text" icon={<ReloadOutlined />} onClick={onResetOverrides}>
              撤销 {changed} 处修改
            </Button>
          )}
          <Tooltip title="高亮命中的关键词，并标出重点经历">
            <Switch
              size="small"
              checked={highlight}
              onChange={onHighlightChange}
              checkedChildren={<HighlightOutlined />}
              unCheckedChildren={<HighlightOutlined />}
            />
          </Tooltip>
          <Select<Zoom>
            size="small"
            value={zoom}
            onChange={setZoom}
            style={{ width: 88 }}
            options={ZOOM_OPTIONS}
          />
          <Dropdown
            disabled={!effective}
            menu={{
              items: [
                { key: 'print', icon: <PrinterOutlined />, label: '打印 / 另存为 PDF' },
                { key: 'html', icon: <DownloadOutlined />, label: '导出 HTML（与预览一致）' },
                { key: 'markdown', icon: <DownloadOutlined />, label: '导出 Markdown' },
                { key: 'json', icon: <DownloadOutlined />, label: '导出 JSON（结果数据）' },
              ],
              onClick: ({ key }) => {
                if (key === 'print') onPrint();
                else onExport(key as 'html' | 'markdown' | 'json');
              },
            }}
          >
            <Button size="small" icon={<DownloadOutlined />}>
              导出
            </Button>
          </Dropdown>
        </Space>
      </div>

      <div className="preview-body" ref={bodyRef}>
        {stale && result && (
          <Alert
            className="stale-alert"
            type="warning"
            showIcon
            title="经历库已变更，当前简历基于旧数据生成"
            action={
              <Button size="small" type="primary" loading={generating} onClick={onRegenerate}>
                重新生成
              </Button>
            }
          />
        )}

        {tab === 'preview' &&
          (result ? (
            <div className="sheet-scroll">
              <div style={{ zoom: scale }}>
                <ResumeSheet
                  resume={result.resume}
                  overrides={overrides}
                  highlight={highlight}
                  interactive
                  onOverride={onOverride}
                />
              </div>
            </div>
          ) : (
            <div className="preview-empty">
              <Empty
                image={Empty.PRESENTED_IMAGE_SIMPLE}
                description={
                  <span>
                    在右侧粘贴岗位 JD，点击「生成针对性简历」
                    <br />
                    助手会从经历库中挑选相关经历，并决定每段经历展开到什么程度
                  </span>
                }
              />
            </div>
          ))}

        {tab === 'analysis' && result && (
          <div className="analysis-pane">
            <AnalysisView result={result} />
          </div>
        )}

        {tab === 'selection' && result && (
          <div className="analysis-pane">
            <SelectionView
              result={result}
              forceInclude={forceInclude}
              forceExclude={forceExclude}
              onForceChange={onForceChange}
              onApply={onRegenerate}
              generating={generating}
            />
          </div>
        )}
      </div>
    </div>
  );
}
