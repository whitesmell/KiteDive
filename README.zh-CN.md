<p align="center"><img src="src-tauri/icons/icon.png" width="96" alt="KiteDive app icon"></p>

[English](README.md) · **简体中文**

# KiteDive

**面向 Apple Silicon Mac 的开源 Skydive 替代方案。** 在 Chrome 或 Safari 中查找资料，逐字核对引用，并保留原网页供你复查。你也可以离线口述指令、启动应用。

**macOS 14+** · **Apple Silicon** · 中文界面 · [MIT](LICENSE)

**[下载 KiteDive v0.3.0 预览版（Apple Silicon · DMG）](https://github.com/whitesmell/KiteDive/releases/download/v0.3.0/KiteDive-v0.3.0-macOS-arm64.dmg)** · [发布说明](https://github.com/whitesmell/KiteDive/releases/tag/v0.3.0) · [SHA-256](https://github.com/whitesmell/KiteDive/releases/download/v0.3.0/SHA256SUMS)

打开磁盘映像，将 KiteDive 拖入「应用程序」。安装包已包含离线语音模型。预览版使用本地签名，未经 Apple 公证，macOS 可能会阻止首次启动。

[快速上手](#快速上手) · [浏览器示例](#从一个过期链接开始) · [隐私与权限](#隐私与权限) · [源码构建](#源码构建)

## v0.4.5 开发预览

以下功能已进入本地开发版，公开源码和 v0.3.0 安装包暂未包含。

- **把原文和链接写入 TextEdit**。在下方浏览器示例末尾加上「然后在文本编辑中新建文稿，写入证据和链接」。确认「查询并新建文稿」后，KiteDive 将核对过的引文和网址写入未保存的新文稿，再读回文字检查结果。
- **继续网页任务**。点击「暂停任务」，五分钟内选择「继续」。应用会重新核对浏览器页面，跳过已完成的步骤。向桌面应用发出写入指令后，恢复功能会停用，避免重复输入。
- **连接 MCP 客户端**。本地服务（`--mcp`）通过标准输入输出提供诊断、窗口列表、观察和操作工具。执行操作前须先观察窗口，取得有效期 30 秒的一次性令牌。请只连接可信任的客户端，窗口内容可能对其可见。
- **检查运行环境**。用 `--doctor` 启动应用可执行文件，检查权限和离线语音组件。偏好设置中可分别选择主模型、网页验收模型和备用模型。

## 快速上手

1. 按 **⌃⌥空格** 唤起浮窗，按 **⌥↓** 展开，选择「执行」。
2. 输入「打开计算器」，英文系统可用「打开 Calculator」。启动本机应用无需密钥。
3. 按 **⌘D** 口述指令。Silero VAD 检测停顿，SenseVoice 在本机转写。大部分指令会生成可编辑的草稿。执行模式下，明确的 QQ 音乐点歌指令可能直接执行。
4. 要试下面的网页查询，请先[配置模型网关](#配置模型网关)，授予辅助功能权限。保持未选窗口，粘贴指令，确认发送范围后再开始。

## 从一个过期链接开始

> 打开 https://github.com/rust-lang/rust/releases/tag/1.80.0 ，如果不是最新正式版，请从该项目的发布列表找到最新正式版并打开详情页。

KiteDive 通过 macOS 辅助功能读取页面。模型从页面上的链接中选择下一步，应用在跳转前复查链接。如果发布列表新增了条目，应用可以重新读取并选择。路径失效时，它可以返回上一页或尝试同站备用入口。

报告成功前，KiteDive 会核对引用是否出现在最终页面。你可以在保留的页面上查看版本号和日期。判断哪一版最新，还需要看发布顺序。

- **切换应用**。只读查询期间可以做别的事。切走目标页面或编辑页面可能中止查询。
- **随时接管**。点击停止或双击 Esc。已经提交给 macOS 的操作无法撤销。
- **查询限制**。每次最多导航 7 次、重新规划 2 次、换路 2 次，总时限 100 秒。浏览器助手不能填写表单或执行 Shell 命令。

## 隐私与权限

| 任务 | 本机处理和发送范围 |
| --- | --- |
| 启动应用 | 在本机按名称查找，无需截图或调用模型。 |
| 语音输入 | 需要麦克风权限。默认本机转写，选择网关转写后需逐段确认上传。 |
| 查询公开网页 | 需要辅助功能权限，无需录屏。网关会收到指令、本次导航记录、页面标题、部分链接和正文。 |
| 请求窗口指引 | 需要屏幕录制权限，网关会收到所选窗口画面和控件名称。执行操作还需要辅助功能权限。 |
| QQ 音乐点歌 | 实验功能。在本机核对歌曲、歌手和播放进度。可选的原唱判断会将歌名和候选歌手发给网关。 |

网关可能将请求转发给模型提供方。建议先用公开页面，避开登录后的私人信息，并移开窗口中的敏感内容。通用窗口操作目前限于 Finder 的部分控件和 TextEdit 空白文稿输入。

### 配置模型网关

请自备支持 `/models` 和 `/chat/completions` 的网关，默认地址为 `http://127.0.0.1:3425/v1`，远程地址须使用 HTTPS。请核对网关是否支持[所需模型](src-tauri/src/model.rs)。

按 **⌘,** 将密钥存入 macOS 钥匙串并检查模型。也可以在终端设置 `OPENAI_BASE_URL`，再从同一终端运行 `release/KiteDive.app/Contents/MacOS/KiteDive`。`OPENAI_API_KEY` 优先于钥匙串。

## 源码构建

准备带 macOS 14+ SDK 的 Xcode Command Line Tools、稳定版 Rust 和 Node.js 22.12+（推荐 24）。

```sh
git clone https://github.com/whitesmell/KiteDive.git
cd KiteDive
npm ci
npm run mac
open release/KiteDive.app
```

首次构建会下载并校验语音模型和运行库。应用使用本地签名，未经公证。运行 `npm run mac -- --dmg` 生成磁盘映像，运行 `npm test` 构建前端并执行 Rust 默认测试。

## 许可

项目源码采用 [MIT 许可](LICENSE)。[打包脚本](scripts/bundle-speech.sh)下载的模型和运行库沿用各自许可。
