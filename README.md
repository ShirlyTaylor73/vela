# Vela

跨窗口划词翻译工具，支持 Windows、macOS 和 Linux。选中文字后，窗口贴在光标旁边，翻译、解释、润色或朗读，看完即关，不记住译文。

Vela is a selection translator for Windows, macOS and Linux. Select text and a small window appears next to the cursor to translate, explain, polish, or read it aloud. It closes when you are done and does not remember the result.

本仓库是 [JohnneyLee/vela](https://github.com/JohnneyLee/vela) 的分支，增加了 macOS 和 Linux 支持。

## 各平台支持的功能

| 功能 | Windows 10 / 11 (x64) | macOS 13.4+ (Apple 芯片) | Linux (x64) |
| --- | --- | --- | --- |
| 输入翻译、解释、润色、离线翻译 | ✓ | ✓ | ✓ |
| 翻译剪贴板 | ✓ | ✓ | ✓（快捷键仅 X11） |
| 划词小图标、快捷键取词 | ✓ | ✓ | — |
| 替换原文与撤销 | ✓ | ✓ | — |
| 截图翻译 | ✓ | — | — |
| 朗读 | ✓ | — | — |

## 下载

从 [GitHub Releases](https://github.com/ShirlyTaylor73/vela/releases) 下载对应平台的安装包，不需要编译。

- **Windows**：双击 `.exe` 安装。Windows 11 自带 WebView2；Windows 10 若提示缺少 WebView2，按提示安装即可。程序没有代码签名，第一次运行时 SmartScreen 可能提示「未知发布者」，点「仍要运行」。
- **macOS**：打开 `.dmg`，把 Vela 拖进「应用程序」。程序没有经过 Apple 公证，第一次打开会被拦下：到「系统设置 → 隐私与安全性」页面底部点「仍要打开」。然后按提示在「辅助功能」里打开 Vela，划词才能使用。Vela 常驻菜单栏，不显示 Dock 图标。
- **Linux**：需要 Ubuntu 24.04 或 glibc 2.38 以上的发行版。安装 `.deb`，或给 `.AppImage` 加上执行权限后运行。

从原版 0.1.x 升级需要手动安装一次，之后可以在设置里检查更新。

## Download

Get the installer for your platform from [GitHub Releases](https://github.com/ShirlyTaylor73/vela/releases).

- **Windows** 10 or 11, x64: run the `.exe`. It is unsigned, so SmartScreen may warn the first time; choose "Run anyway".
- **macOS** 13.4 or later, Apple silicon: open the `.dmg` and drag Vela to Applications. It is not notarized, so allow it under System Settings → Privacy & Security → "Open Anyway", then turn on Vela under Accessibility. It lives in the menu bar.
- **Linux**, x64, glibc 2.38 or later (Ubuntu 24.04): install the `.deb` or run the `.AppImage`. Reading selections from other apps is not supported yet.

## 功能

- **取词翻译**：选中文字，旁边出现小图标；点开直接显示翻译，在卡片顶部可以切换到释 / 润 / 读。小图标可以在设置里关闭，只用快捷键。
- **四类操作**：翻译、解释（含词性/音标/例句）、润色（三档力度，逐词对比，可问「为什么这样改」）、朗读。
- **机器翻译**：Google、MyMemory、DeepL、离线（OPUS-MT）。
- **AI 翻译**：免费公共服务、DeepSeek、OpenAI、Moonshot Kimi、Google Gemini、Ollama（本机）。
- **对照显示**：并排对照 / AI 优先 / 机器翻译优先 / 自动，四档可切换。
- **截图翻译**：框选屏幕区域，识别文字后翻译并盖回原位（Windows）。
- **写回与撤销**：在可编辑的窗口里，可把译文替换回原文处，并支持撤销。
- **主题**：跟随系统 / 浅色 / 深色 / 护眼绿 / 暖色米黄。
- **母语设置**：中文 / English / 日本語，决定翻译方向（原文是母语时译成英文，否则译成母语）。
- **完全本地模式**：只用离线翻译和 Ollama，不把文字发到任何外网服务。

## 使用

- **划词**：选中文字，点旁边的小图标就会翻译；要解释、润色或朗读，在卡片顶部切换。
- **快捷键**：`Ctrl+Alt+T` 取当前选中文字，并执行推荐的操作。
- **翻译剪贴板**：`Ctrl+Alt+Shift+T` 读取一次剪贴板里的文字并翻译（可在设置里改这个快捷键）。
- **截图翻译**：`Ctrl+Alt+S`（Windows）。
- **手动输入**：从托盘或菜单栏打开 Vela，直接打字，回车翻译。
- **关闭**：点 × 或按 `Esc`，清掉这一轮的原文和译文。

macOS 上 `Ctrl+Alt` 就是 `Control+Option`（⌃⌥）。Linux 的 Wayland 会话没有全局快捷键，请从托盘菜单打开。

## 隐私

原文和译文都不写入磁盘、不写进日志。文字会发送到对应的翻译服务：

| 服务 | 文字发往 | 是否需要 Key |
| --- | --- | --- |
| Google 机器翻译 | translate.googleapis.com | 否 |
| MyMemory | api.mymemory.translated.net | 否 |
| DeepL | api.deepl.com | 是 |
| 免费 AI | text.pollinations.ai | 否 |
| DeepSeek | api.deepseek.com | 是 |
| OpenAI | api.openai.com | 是 |
| Moonshot Kimi | api.moonshot.cn | 是 |
| Google Gemini | generativelanguage.googleapis.com | 是 |
| Ollama | 本机 localhost:11434 | 否 |
| 离线翻译 | 本机（首次使用会从 Hugging Face 下载模型） | 否 |

- **完全本地模式**：只使用离线翻译和 Ollama，不发送任何文字到外网。注意：离线模型第一次使用时需要联网下载一次，之后留在本机。
- **API Key**：加密保存在本机，不写进设置文件，也不出现在日志里。Windows 用 DPAPI，macOS 用钥匙串，Linux 用 Secret Service（GNOME Keyring、KWallet）；系统没有可用的密钥环时会报错，不会改存明文。

## 已知限制

- 程序没有正式的代码签名，首次打开会有系统警告。
- 免费 AI 由第三方提供，同一网络一次只处理一个请求、两次至少间隔 45 秒、每天最多 100 次，所以连续使用时要排队。经常用 AI 建议在设置里填自己的 Key，或使用 Ollama。
- 遇到不支持直接取词的软件，可以手动复制文字，再按 `Ctrl+Alt+Shift+T`。
- Windows：以管理员权限运行的窗口里，普通权限的 Vela 无法发送复制按键，取不到词；可以给 Vela 管理员权限，或手动复制后翻译剪贴板。
- macOS：更新后「辅助功能」授权可能失效，需要在列表里用「−」移除旧的 Vela 再重新打开；钥匙串也可能再次询问密码。
- macOS：替换和撤销按美式键盘的键位发送按键，使用 QWERTZ、AZERTY 等布局时可能不生效。

## 从源码构建

需要 Node.js 和 Rust。macOS 还需要 Xcode 命令行工具；Linux 需要的系统库见 [ci.yml](.github/workflows/ci.yml)。

```text
npm install
npm run tauri dev
npm run tauri build -- --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

安装包生成在 `src-tauri/target/release/bundle/`。去掉 `--config` 会同时生成签名的更新包，需要更新私钥。

## Build from source

Node.js and Rust are required, plus the Xcode Command Line Tools on macOS or the system libraries listed in [ci.yml](.github/workflows/ci.yml) on Linux. Run the commands above; installers are written to `src-tauri/target/release/bundle/`.

## 许可

[MIT](LICENSE)
