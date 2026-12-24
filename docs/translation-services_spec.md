# 翻译服务整合规格

日期：2026-12-23。状态：已确认，按本规格实现。

## 目标

- 机器翻译保留 Google、微软、DeepL 和离线（OPUS-MT），去掉 MyMemory。
- AI 不再按服务商区分，改为按接口类型区分，用户自己填地址、Key 和模型。
- 默认的免费 AI 换成 B 站 Index-Translate，不需要任何配置。

## 机器翻译

| id | 名称 | 请求地址 | Key |
| --- | --- | --- | --- |
| `google`（默认） | Google | `translate.googleapis.com` | 否 |
| `microsoft` | 微软 | `edge.microsoft.com/translate/translatetext` | 否 |
| `deepl` | DeepL | `api.deepl.com`，Key 以 `:fx` 结尾时用 `api-free.deepl.com` | 是 |
| `offline` | 离线 | 本机，首次使用从 Hugging Face 下载模型 | 否 |

- 微软用 Edge 浏览器自带翻译的接口，和 Google 一样属于非官方公开接口。语言代码为 `zh-Hans`、`en`、`ja`。
- 设置页和结果卡的下拉框都列出这四项。选了 DeepL 但没有 Key 时，结果卡提示去设置里填写。
- 旧设置里的 `mymemory` 读取时改为 `google`。

## AI

### 免费 AI

- 固定 id `free`，名称“免费 AI（B 站 Index-Translate）”，始终可用，不能编辑或删除。
- OpenAI 兼容接口，地址 `https://index-translate.bilibili.com/v1`，模型 `Index-Translate-9B`，不发送 Key。
- 选 9B 的依据：2B 会把中文润色成英文；35B 实测约 18 秒并出现 504；9B 译、释、润都正常，约 1–4 秒。
- 随 Pollinations 一起去掉排队逻辑（`FREE_SLOT`）和“可能需要排队”的提示。

### 自定义配置

每套配置包含：`id`、名称、接口类型、地址、模型。可以保存多套，按名称切换。Key 单独加密保存。

| `kind` | 显示名 | 默认地址 | 请求 | 鉴权头 |
| --- | --- | --- | --- | --- |
| `openai` | OpenAI 兼容 | `https://api.openai.com/v1` | `/chat/completions` | `Authorization: Bearer` |
| `responses` | OpenAI Responses | `https://api.openai.com/v1` | `/responses`，带 `store: false` | `Authorization: Bearer` |
| `anthropic` | Anthropic | `https://api.anthropic.com` | `/v1/messages`，带 `max_tokens` | `x-api-key`、`anthropic-version` |
| `gemini` | Google Gemini | `https://generativelanguage.googleapis.com/v1beta` | `/models/{模型}:streamGenerateContent?alt=sse` | `x-goog-api-key` |
| `ollama` | Ollama | `http://localhost:11434` | `/v1/chat/completions` | 无 |

- **地址容错**：去掉末尾斜杠；粘贴了完整请求地址时去掉已知的接口路径；只填域名时补上默认版本号（`/v1` 或 `/v1beta`）；Anthropic 的地址带不带 `/v1` 都可以。
- **Key**：可以不填（本机的 LM Studio 等服务不需要）。服务返回 401、403 时提示检查 Key。
- **模型**：可以手填，也可以点“获取列表”从服务读取后选择。Ollama 不填模型时用第一个已安装的模型。
- **代理**：地址是本机或局域网时直连，不走系统代理。
- **流式输出**：四种格式的增量文字、流内错误、模型拒答都要识别；思考内容不显示。
- **操作**：“保存并测试”先保存再发一条最短的请求，成功后切换到这套配置；“删除”同时删掉 Key，正在使用时切回免费 AI。

### 完全本地模式

- 强制使用离线翻译和本机的 Ollama 配置。
- “本机”指地址是 `localhost`、`127.0.0.0/8` 或 `::1`。Ollama 配置填了其他机器的地址时不算本机。
- 当前没有本机 Ollama 配置时，自动加入一套默认的（id 为 `ollama`）。
- 模型列表和连接测试同样只允许访问本机。

## 存储

- `settings.json` 增加 `aiProfiles` 数组，`aiSource` 保存 `free` 或某套配置的 `id`；指向不存在的配置时改为 `free`。
- Key 以配置 `id` 为名存进平台密钥存储。新配置的 `id` 形如 `ai-<十六进制>`，只允许小写字母、数字和连字符。
- 配置只通过专用命令增删改。`save_settings` 始终沿用磁盘上的 `aiProfiles`，避免结果卡或设置页用旧数据覆盖。

### 从旧版迁移

`settings.json` 里没有 `aiProfiles` 时执行一次：

- 有 Key 或正在使用的 DeepSeek、OpenAI、Moonshot、Gemini，各转成一套配置，沿用原来的模型名；`id` 沿用旧名，所以 Key 不用重新填。
- 正在使用 Ollama 或选过 Ollama 模型时，转成一套 Ollama 配置。
- 正在使用的服务保持选中。

## 界面

- **设置页 AI 部分**：“使用”下拉框列出免费 AI、各套配置和“＋ 添加服务…”。选中配置后显示名称、接口、地址、Key、模型和操作按钮。
- **结果卡 ··· 菜单**：AI 引擎列出免费 AI 和各套配置的名称。结果旁的来源标签也用配置名称。
- 配置变化后结果卡立即更新，不需要重启。

## 验收

- 单元测试：地址拼接、四种格式的流式解析（含跨网络分块的汉字和流内错误）、旧设置迁移、本地模式选择、Key 不写进设置文件。
- 本机模拟服务测试：每种接口的路径、鉴权头和请求体。
- 真实服务：Google、微软、免费 AI 的译、释、润；用 B 站接口验证 OpenAI 兼容和 Responses 两种格式。
- Anthropic、Gemini 和 DeepL 的真实请求需要用户自己的 Key，由用户在设置页点“保存并测试”确认。
- 三个平台 CI 构建通过；macOS 上替换安装后检查设置页和结果卡。
