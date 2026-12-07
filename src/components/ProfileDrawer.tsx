import { useEffect, useRef, useState } from 'react';
import {
  Button,
  Card,
  Col,
  Drawer,
  Form,
  Input,
  InputNumber,
  Row,
  Select,
  Space,
  Tabs,
  Typography,
} from 'antd';
import {
  ArrowDownOutlined,
  ArrowUpOutlined,
  DeleteOutlined,
  DownloadOutlined,
  MinusCircleOutlined,
  PlusOutlined,
  SaveOutlined,
  UploadOutlined,
} from '@ant-design/icons';
import type { Profile } from '../types';

const { Text } = Typography;

type Path = (string | number)[];

interface Props {
  open: boolean;
  profile: Profile | null;
  onClose: () => void;
  onSave: (p: Profile) => Promise<void>;
  onImport: () => void;
  onExport: () => void;
  saving: boolean;
  profileFile: string;
}

const TOKEN_SEP = [',', '，', '、', ';', '；'];

/** 经历要点列表（工作经历与项目经历共用）。 */
function BulletsField({ name }: { name: Path }) {
  return (
    <Form.List name={name}>
      {(fields, { add, remove }) => (
        <div className="bullet-editor">
          <div className="bullet-editor-head">经历要点（每条写一个成果，尽量带数字）</div>
          {fields.map((field, index) => (
            <div className="bullet-editor-row" key={field.key}>
              <span className="bullet-index">{index + 1}</span>
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Form.Item
                name={[field.name, 'text']}
                className="bullet-text-item"
                rules={[{ required: true, message: '请填写要点内容' }]}
              >
                <Input.TextArea autoSize={{ minRows: 1, maxRows: 4 }} placeholder="动词开头 + 做了什么 + 结果（带数字）" />
              </Form.Item>
              <Form.Item name={[field.name, 'tags']} className="bullet-tags-item">
                <Select mode="tags" tokenSeparators={TOKEN_SEP} placeholder="关键词" />
              </Form.Item>
              <Button type="text" danger icon={<MinusCircleOutlined />} onClick={() => remove(field.name)} />
            </div>
          ))}
          <Button type="dashed" size="small" icon={<PlusOutlined />} onClick={() => add({ id: '', text: '', tags: [] })}>
            添加要点
          </Button>
        </div>
      )}
    </Form.List>
  );
}

function ListTools({
  index,
  total,
  onMove,
  onRemove,
}: {
  index: number;
  total: number;
  onMove: (from: number, to: number) => void;
  onRemove: () => void;
}) {
  return (
    <Space size={2}>
      <Button size="small" icon={<ArrowUpOutlined />} disabled={index === 0} onClick={() => onMove(index, index - 1)} />
      <Button
        size="small"
        icon={<ArrowDownOutlined />}
        disabled={index === total - 1}
        onClick={() => onMove(index, index + 1)}
      />
      <Button size="small" danger icon={<DeleteOutlined />} onClick={onRemove} />
    </Space>
  );
}

/** 证件照：选图后在浏览器里压缩成小尺寸 JPEG，以 data URL 存进经历库。 */
function PhotoField() {
  const form = Form.useFormInstance();
  const photo = (Form.useWatch(['basics', 'photo'], form) as string | undefined) ?? '';
  const inputRef = useRef<HTMLInputElement>(null);

  const onFile = (file: File) => {
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const scale = Math.min(1, 240 / img.width, 340 / img.height);
        const w = Math.max(1, Math.round(img.width * scale));
        const h = Math.max(1, Math.round(img.height * scale));
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, w, h);
        form.setFieldValue(['basics', 'photo'], canvas.toDataURL('image/jpeg', 0.88));
      };
      img.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  };

  return (
    <Form.Item label="证件照（可选，显示在简历右上角）">
      <Form.Item name={['basics', 'photo']} hidden>
        <Input />
      </Form.Item>
      <Space>
        {photo ? <img src={photo} alt="证件照" className="photo-preview" /> : <div className="photo-empty">照片</div>}
        <input
          ref={inputRef}
          type="file"
          accept="image/*"
          style={{ display: 'none' }}
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) onFile(f);
            e.target.value = '';
          }}
        />
        <Button onClick={() => inputRef.current?.click()}>上传照片</Button>
        {photo && (
          <Button danger type="text" onClick={() => form.setFieldValue(['basics', 'photo'], '')}>
            移除
          </Button>
        )}
      </Space>
    </Form.Item>
  );
}

function BasicsTab() {
  return (
    <>
      <PhotoField />
      <Row gutter={12}>
        <Col span={8}>
          <Form.Item name={['basics', 'name']} label="姓名" rules={[{ required: true, message: '请填写姓名' }]}>
            <Input placeholder="姓名" />
          </Form.Item>
        </Col>
        <Col span={16}>
          <Form.Item name={['basics', 'headline']} label="一句话定位">
            <Input placeholder="如：后端工程师 · 6 年 / 产品经理 · 3 年" />
          </Form.Item>
        </Col>
      </Row>
      <Row gutter={12}>
        <Col span={8}>
          <Form.Item name={['basics', 'phone']} label="电话">
            <Input />
          </Form.Item>
        </Col>
        <Col span={8}>
          <Form.Item name={['basics', 'email']} label="邮箱">
            <Input />
          </Form.Item>
        </Col>
        <Col span={8}>
          <Form.Item name={['basics', 'location']} label="城市">
            <Input />
          </Form.Item>
        </Col>
      </Row>
      <Row gutter={12}>
        <Col span={6}>
          <Form.Item name={['basics', 'website']} label="个人网站">
            <Input />
          </Form.Item>
        </Col>
        <Col span={6}>
          <Form.Item name={['basics', 'github']} label="GitHub">
            <Input />
          </Form.Item>
        </Col>
        <Col span={6}>
          <Form.Item name={['basics', 'yearsOfExperience']} label="工作年限（自动计算）">
            <InputNumber min={0} max={50} style={{ width: '100%' }} />
          </Form.Item>
        </Col>
        <Col span={6}>
          <Form.Item name={['basics', 'customContact']} label="联系行补充" tooltip="显示在联系方式最前面，如：中共党员">
            <Input placeholder="如：中共党员" />
          </Form.Item>
        </Col>
      </Row>
      <Form.Item name={['basics', 'summary']} label="通用个人总结（不针对具体岗位，可留空）">
        <Input.TextArea autoSize={{ minRows: 2, maxRows: 5 }} />
      </Form.Item>
    </>
  );
}

function WorkTab() {
  return (
    <Form.List name="work">
      {(fields, { add, remove, move }) => (
        <>
          {fields.map((field, index) => (
            <Card
              key={field.key}
              size="small"
              className="editor-card"
              title={`工作经历 ${index + 1}`}
              extra={<ListTools index={index} total={fields.length} onMove={move} onRemove={() => remove(field.name)} />}
            >
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Row gutter={12}>
                <Col span={8}>
                  <Form.Item
                    name={[field.name, 'company']}
                    label="公司"
                    rules={[{ required: true, message: '请填写公司' }]}
                  >
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={8}>
                  <Form.Item
                    name={[field.name, 'title']}
                    label="职位"
                    rules={[{ required: true, message: '请填写职位' }]}
                  >
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={8}>
                  <Form.Item name={[field.name, 'department']} label="部门">
                    <Input />
                  </Form.Item>
                </Col>
              </Row>
              <Row gutter={12}>
                <Col span={5}>
                  <Form.Item name={[field.name, 'start']} label="开始">
                    <Input placeholder="2022-04" />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'end']} label="结束">
                    <Input placeholder="至今 / 2024-03" />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'location']} label="城市">
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={9}>
                  <Form.Item name={[field.name, 'tags']} label="关键词（回车添加）">
                    <Select mode="tags" tokenSeparators={TOKEN_SEP} placeholder="技术栈、领域、角色" />
                  </Form.Item>
                </Col>
              </Row>
              <Form.Item name={[field.name, 'summary']} label="一句话概述（相关度低时压缩成这一行）">
                <Input />
              </Form.Item>
              <BulletsField name={[field.name, 'bullets']} />
            </Card>
          ))}
          <Button
            type="dashed"
            block
            icon={<PlusOutlined />}
            onClick={() =>
              add({
                id: '',
                company: '',
                title: '',
                department: '',
                location: '',
                start: '',
                end: '',
                summary: '',
                tags: [],
                bullets: [],
              })
            }
          >
            添加工作经历
          </Button>
        </>
      )}
    </Form.List>
  );
}

function ProjectsTab() {
  return (
    <Form.List name="projects">
      {(fields, { add, remove, move }) => (
        <>
          {fields.map((field, index) => (
            <Card
              key={field.key}
              size="small"
              className="editor-card"
              title={`项目 ${index + 1}`}
              extra={<ListTools index={index} total={fields.length} onMove={move} onRemove={() => remove(field.name)} />}
            >
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Row gutter={12}>
                <Col span={9}>
                  <Form.Item
                    name={[field.name, 'name']}
                    label="项目名称"
                    rules={[{ required: true, message: '请填写项目名称' }]}
                  >
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'role']} label="担任角色">
                    <Input placeholder="负责人 / 核心开发" />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'organization']} label="所属组织">
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'link']} label="链接">
                    <Input />
                  </Form.Item>
                </Col>
              </Row>
              <Row gutter={12}>
                <Col span={5}>
                  <Form.Item name={[field.name, 'start']} label="开始">
                    <Input placeholder="2023-02" />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'end']} label="结束">
                    <Input placeholder="2023-11" />
                  </Form.Item>
                </Col>
                <Col span={14}>
                  <Form.Item name={[field.name, 'tags']} label="关键词（回车添加）">
                    <Select mode="tags" tokenSeparators={TOKEN_SEP} placeholder="技术栈、领域" />
                  </Form.Item>
                </Col>
              </Row>
              <Form.Item name={[field.name, 'summary']} label="一句话概述">
                <Input />
              </Form.Item>
              <BulletsField name={[field.name, 'bullets']} />
            </Card>
          ))}
          <Button
            type="dashed"
            block
            icon={<PlusOutlined />}
            onClick={() =>
              add({
                id: '',
                name: '',
                role: '',
                organization: '',
                start: '',
                end: '',
                link: '',
                summary: '',
                tags: [],
                bullets: [],
              })
            }
          >
            添加项目
          </Button>
        </>
      )}
    </Form.List>
  );
}

function SkillsTab() {
  return (
    <Form.List name="skills">
      {(fields, { add, remove }) => (
        <>
          {fields.map((field, index) => (
            <Row gutter={12} key={field.key} align="top">
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Col span={6}>
                <Form.Item
                  name={[field.name, 'category']}
                  label={index === 0 ? '分类' : undefined}
                  rules={[{ required: true, message: '请填写分类' }]}
                >
                  <Input placeholder="后端 / 云原生 / 产品" />
                </Form.Item>
              </Col>
              <Col span={16}>
                <Form.Item name={[field.name, 'items']} label={index === 0 ? '技能项（回车添加）' : undefined}>
                  <Select mode="tags" tokenSeparators={TOKEN_SEP} placeholder="Go、MySQL、Kubernetes…" />
                </Form.Item>
              </Col>
              <Col span={2}>
                <Button
                  type="text"
                  danger
                  icon={<DeleteOutlined />}
                  onClick={() => remove(field.name)}
                  style={{ marginTop: index === 0 ? 30 : 4 }}
                />
              </Col>
            </Row>
          ))}
          <Button type="dashed" block icon={<PlusOutlined />} onClick={() => add({ id: '', category: '', items: [] })}>
            添加技能分类
          </Button>
        </>
      )}
    </Form.List>
  );
}

function EducationTab() {
  return (
    <Form.List name="education">
      {(fields, { add, remove, move }) => (
        <>
          {fields.map((field, index) => (
            <Card
              key={field.key}
              size="small"
              className="editor-card"
              title={`教育经历 ${index + 1}`}
              extra={<ListTools index={index} total={fields.length} onMove={move} onRemove={() => remove(field.name)} />}
            >
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Row gutter={12}>
                <Col span={8}>
                  <Form.Item
                    name={[field.name, 'school']}
                    label="学校"
                    rules={[{ required: true, message: '请填写学校' }]}
                  >
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={5}>
                  <Form.Item name={[field.name, 'degree']} label="学历">
                    <Input placeholder="本科 / 硕士" />
                  </Form.Item>
                </Col>
                <Col span={7}>
                  <Form.Item name={[field.name, 'major']} label="专业">
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={2}>
                  <Form.Item name={[field.name, 'start']} label="开始">
                    <Input placeholder="2015-09" />
                  </Form.Item>
                </Col>
                <Col span={2}>
                  <Form.Item name={[field.name, 'end']} label="结束">
                    <Input placeholder="2019-06" />
                  </Form.Item>
                </Col>
              </Row>
              <Row gutter={12}>
                <Col span={6}>
                  <Form.Item name={[field.name, 'gpa']} label="GPA / 排名">
                    <Input />
                  </Form.Item>
                </Col>
                <Col span={18}>
                  <Form.Item name={[field.name, 'honors']} label="荣誉与奖项">
                    <Input />
                  </Form.Item>
                </Col>
              </Row>
            </Card>
          ))}
          <Button
            type="dashed"
            block
            icon={<PlusOutlined />}
            onClick={() =>
              add({ id: '', school: '', degree: '', major: '', start: '', end: '', gpa: '', honors: '' })
            }
          >
            添加教育经历
          </Button>
        </>
      )}
    </Form.List>
  );
}

const EXTRA_CATEGORIES = ['证书', '奖项', '开源', '语言', '专利', '论文', '其他'];

function ExtrasTab() {
  return (
    <Form.List name="extras">
      {(fields, { add, remove }) => (
        <>
          {fields.map((field, index) => (
            <Row gutter={12} key={field.key} align="top">
              <Form.Item name={[field.name, 'id']} hidden>
                <Input />
              </Form.Item>
              <Col span={4}>
                <Form.Item name={[field.name, 'category']} label={index === 0 ? '类别' : undefined}>
                  <Select options={EXTRA_CATEGORIES.map((c) => ({ label: c, value: c }))} />
                </Form.Item>
              </Col>
              <Col span={8}>
                <Form.Item
                  name={[field.name, 'title']}
                  label={index === 0 ? '名称' : undefined}
                  rules={[{ required: true, message: '请填写名称' }]}
                >
                  <Input />
                </Form.Item>
              </Col>
              <Col span={4}>
                <Form.Item name={[field.name, 'period']} label={index === 0 ? '时间' : undefined}>
                  <Input placeholder="2023" />
                </Form.Item>
              </Col>
              <Col span={7}>
                <Form.Item name={[field.name, 'detail']} label={index === 0 ? '补充说明' : undefined}>
                  <Input />
                </Form.Item>
              </Col>
              <Col span={1}>
                <Button
                  type="text"
                  danger
                  icon={<DeleteOutlined />}
                  onClick={() => remove(field.name)}
                  style={{ marginTop: index === 0 ? 30 : 4 }}
                />
              </Col>
            </Row>
          ))}
          <Button
            type="dashed"
            block
            icon={<PlusOutlined />}
            onClick={() => add({ id: '', category: '证书', title: '', period: '', detail: '' })}
          >
            添加其他信息
          </Button>
        </>
      )}
    </Form.List>
  );
}

export function ProfileDrawer({ open, profile, onClose, onSave, onImport, onExport, saving, profileFile }: Props) {
  const [form] = Form.useForm<Profile>();
  const [version, setVersion] = useState(0);

  // 打开或经历库更新时整体重建表单，确保 initialValues 生效。
  useEffect(() => {
    if (open) setVersion((v) => v + 1);
  }, [open, profile]);

  const handleSave = async () => {
    try {
      const values = await form.validateFields();
      await onSave(values);
    } catch {
      // 校验失败时 antd 已在对应字段下方给出提示。
    }
  };

  return (
    <Drawer
      open={open}
      onClose={onClose}
      size={980}
      title="经历库"
      destroyOnHidden
      extra={
        <Space>
          <Button icon={<UploadOutlined />} onClick={onImport}>
            导入 JSON
          </Button>
          <Button icon={<DownloadOutlined />} onClick={onExport}>
            导出 JSON
          </Button>
          <Button type="primary" icon={<SaveOutlined />} loading={saving} onClick={handleSave}>
            保存
          </Button>
        </Space>
      }
    >
      <div className="drawer-note">
        <Text type="secondary">
          这里是你全部的经历与经验，写一次即可反复使用。生成简历时，助手只会从中挑选和改写，不会凭空添加内容。
        </Text>
        <div className="hint-text">文件位置：{profileFile}</div>
      </div>
      <Form key={version} form={form} layout="vertical" initialValues={profile ?? undefined} preserve={false}>
        <Tabs
          items={[
            { key: 'basics', label: '基本信息', forceRender: true, children: <BasicsTab /> },
            { key: 'work', label: '工作经历', forceRender: true, children: <WorkTab /> },
            { key: 'projects', label: '项目经历', forceRender: true, children: <ProjectsTab /> },
            { key: 'skills', label: '专业技能', forceRender: true, children: <SkillsTab /> },
            { key: 'education', label: '教育背景', forceRender: true, children: <EducationTab /> },
            { key: 'extras', label: '证书与荣誉', forceRender: true, children: <ExtrasTab /> },
          ]}
        />
      </Form>
    </Drawer>
  );
}
