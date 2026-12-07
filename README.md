# ReAss（简历助手）

按目标岗位的 JD，从你预先写好的「经历库」里挑选相关经历，决定每段经历展开到什么程度，生成一份重点突出、篇幅可控的针对性简历。

Windows 桌面应用：Rust（Tauri v2）后端 + React / Ant Design 界面，打包为单个 exe。

## 特点

- **详略排版**：设定全文要点预算，按相关度分配——重点经历 4–5 条，常规 2–3 条，不相关的只留一行，无关项目省略。
- **两种引擎**：优先使用大模型；未配置或调用失败时自动回退到离线规则匹配，不联网也能用。
- **防幻觉**：大模型输出的每条要点都要能追溯到经历库里的原始要点，其中的数字必须能在原文找到，否则丢弃并回退为原文。
- **多厂商**：下拉选择 DeepSeek、通义千问、智谱、Kimi、豆包、文心、混元、OpenAI、Claude、Gemini 等，一般只需填 API Key；密钥用 Windows DPAPI 加密保存在本机。
- **可微调**：点击要点可查看原文出处并改写或移除；也可以强制保留 / 排除某段经历后重新生成。

## 使用

1. 在「经历库」里写好全部工作经历、项目、技能（只需写一次）。
2. 右侧粘贴岗位 JD，点「生成针对性简历」。
3. 左侧预览结果；「匹配分析」看要求覆盖与缺口，「详略与取舍」看每段经历的评分。
4. 「导出」支持打印 / 另存为 PDF、HTML、Markdown、JSON。

数据全部保存在本机 `%APPDATA%\com.resume.assistant\`。

## 构建

需要 Rust（stable，x86_64-pc-windows-msvc）、Node.js 20.19+、MSVC Build Tools、WebView2 运行时。

```powershell
npm install
npm run app:build      # 产物：src-tauri\target\release\resume-assistant.exe
```

开发模式 `npm run app:dev`，前端类型检查 `npm run typecheck`。

## 目录

```
src/                 前端界面（React + Ant Design）
src-tauri/src/       Rust 后端
  matcher.rs         离线规则引擎：评分与详略排版
  jd.rs / text.rs    JD 解析、分词与词典
  llm.rs             大模型厂商与协议
  guard.rs           防幻觉校验
  skills/            写给大模型的技能指令
  render.rs          预览与导出
```

首次启动内置的是示例经历库，请替换为你自己的真实经历。
