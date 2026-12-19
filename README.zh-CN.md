<p align="center">
  <img src="src-tauri/icons/icon.png" width="96" alt="KiteDive 应用图标">
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

<h1 align="center">KiteDive</h1>

<p align="center">
  <strong>开源、隐私优先的 macOS Skydive 替代方案 —— 内置离线语音、证据核验网页导航与受守卫的 MCP 服务。</strong>
</p>

<p align="center">
  <a href="https://github.com/whitesmell/KiteDive/releases/tag/v0.5.3"><img src="https://img.shields.io/badge/version-v0.5.3-096edc?style=flat-square" alt="版本 v0.5.3"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B%20Apple%20Silicon-111827?style=flat-square&logo=apple&logoColor=white" alt="macOS 14+ Apple Silicon">
  <img src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%202%20%2B%20React-1e293b?style=flat-square" alt="Rust + Tauri 2 + React">
  <img src="https://img.shields.io/badge/voice-Silero%20VAD%20%2B%20SenseVoice%20%E7%A6%BB%E7%BA%BF-059669?style=flat-square" alt="离线语音">
  <img src="https://img.shields.io/badge/MCP-stdio%20%28--mcp%29-d97706?style=flat-square" alt="MCP stdio 服务">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-64748b?style=flat-square" alt="MIT 许可证"></a>
</p>

<p align="center">
  <a href="#界面预览">界面预览</a> ·
  <a href="#v053-核心亮点">核心亮点</a> ·
  <a href="#安全与隐私硬下限">安全与隐私</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#命令行体检---doctor-与-mcp-服务">体检与 MCP</a> ·
  <a href="#系统架构">系统架构</a> ·
  <a href="#迭代路线图">路线图</a> ·
  <a href="#从源码构建">源码构建</a>
</p>

<p align="center">
  <img src="assets/screenshots/zh-CN/capsule-light.png" width="520" alt="KiteDive 悬浮胶囊、Kiki 与权限设置提示">
</p>

**[下载 KiteDive v0.5.3（DMG）](https://github.com/whitesmell/KiteDive/releases/download/v0.5.3/KiteDive-v0.5.3-macOS-arm64.dmg)** · macOS 14+ · Apple Silicon · [更新说明](https://github.com/whitesmell/KiteDive/releases/tag/v0.5.3) · [SHA-256](https://github.com/whitesmell/KiteDive/releases/download/v0.5.3/SHA256SUMS)

构建 22 新增菜单栏入口和胶囊下方的设置提示。打开 DMG，将 KiteDive 拖入「应用程序」。应用采用本地签名，未经 Apple 公证，macOS 可能阻止首次启动。

---

## 界面预览

KiteDive v0.5.3 中文界面。权限状态、任务回放和确认页面使用示例数据。

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/zh-CN/home-quickstart.png" width="380" alt="展开首页与 Spotlight 风格快捷演练行"><br>
      <sub><b>展开首页与新手演练</b> — Spotlight 风格单列快捷启动（应用启动 / 离线语音 / 公开网页核验）</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/zh-CN/replay-timeline.png" width="380" alt="脱敏任务轨迹与证据回放时间轴"><br>
      <sub><b>脱敏轨迹与证据回放</b> — 逐帧查看脱敏 URL、换路原因与核验原文，零录屏存储</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/zh-CN/control-center-basic.png" width="380" alt="纯白陶瓷控制中心 基础场景页签"><br>
      <sub><b>控制中心 · 基础场景</b> — 权限直达复检、安全输入态、截屏自动隐藏浮窗开关与离线语音</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/zh-CN/control-center-advanced.png" width="380" alt="纯白陶瓷控制中心 进阶分工页签"><br>
      <sub><b>控制中心 · 进阶分工</b> — 服务商选择、请求超时与代理设置</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="assets/screenshots/zh-CN/high-risk-confirm.png" width="380" alt="深蓝黑底琥珀边框高危操作防伪确认态"><br>
  <sub><b>高危操作防伪确认态</b> — 深蓝黑底 + 琥珀边框，350ms 武装计时，仅限鼠标指针点击（禁用语音与 Enter/Space）</sub>
</p>

---

## v0.5.3 核心亮点

- **从菜单栏打开完整界面**。点击 KiteDive 菜单栏图标，选择「打开完整界面」或「设置…」。五个菜单项会跟随应用的中文、英文或日语设置切换。
- **按提示完成配置**。缺少屏幕录制、辅助功能权限或远程主模型密钥时，点击胶囊下方的提示即可打开设置。关闭提示后窗口立即收起。本机回环网关（如本地 Ollama）无需密钥，也不会触发缺少密钥的提示。

- **按任务角色选择服务商**。例如，用本地网关规划浏览路径，交给另一家服务商核验网页原文。开始前可查看数据将发往哪些地址。备用网关初始化失败时，任务会停止，避免将备用模型请求误发给原服务商。

- **证据核验网页导航**：通过 macOS 辅助功能（Accessibility）读取 Chrome 或 Safari 页面（无需屏幕录制），自动跟进链接、旧入口回退换路、跨窗口复用已有标签，并在报完成前逐字核对详情页原文证据。
- **跨应用文稿写入与检查点恢复**：在公开网页查询末尾追加 `然后在文本编辑中新建文稿，写入证据和链接`，自动新建未保存文稿并回读核验，支持完成后切换到访达 / 计算器 / 文本编辑。5 分钟内支持中断与重启检查点恢复，已派发桌面写入后严禁重放防重复输入。
- **常驻离线语音（`Silero VAD` + `SenseVoice`）**：新增 `KiteDiveASR --daemon` 常驻识别进程（ONNX 模型仅加载一次，实测第 2 句从 `2096.8ms` 降至 **`119.4ms`**，提速 **17.6×**）。支持免键鼠语音启动本机应用、QQ 音乐点歌、带标点单次句内改口（如 `播放光辉岁月，改成海阔天空`）以及语音暂停/停止控制。
- **通用桌面执行保护**：严格区分未知/截断扫描与已检查控件树（未知期间网关外发为 0），同名按钮按 `ParentTitle > Name` 父容器消歧，写入前执行 `<= 150ms` 目标落稳校验（漂移永久拒绝、零自动重试），投递后核验 Finder 排序列/方向或 TextEdit 回读原文。
- **纯白陶瓷控制中心与脱敏回放**：采用顶部双页签分段控制条（基础场景 / 进阶分工）释放满宽卡片，支持可配置的「系统截屏自动隐藏浮窗」开关（默认关闭方便测试截图，开启切换为 `NSWindowSharingNone`）、桌面写入琥珀警示徽标、3 项新手演练（前 2 项免 API Key）与逐帧脱敏轨迹回放。
- **离线自检与受守卫 MCP 服务**：内置只读 `--doctor` 体检（零凭据输出）与 `--mcp` 本地 JSON-RPC 2.0 stdio MCP 服务，强制执行 `ObserveFirstGuard`（30 秒单次观测 UUID + 版本乐观锁）。

---

## 安全与隐私硬下限

<p align="center">
  <img src="assets/diagrams/safety-pipeline.svg" width="920" alt="KiteDive 安全与隐私硬下限流水线">
</p>

任何像素离开本机或任何操作下发系统之前，原生层与 Rust 核心层都会强制执行以下 Fail-Closed 守卫：

| 防护层级 | 保护机制 |
| --- | --- |
| **外发先脱敏再截断** | `redact_before_truncate` 对 `sk-*`、`Bearer`、`gh*`、`AKIA`、`AIza`、`xox*`、JWT、PEM 私钥与 URL 敏感参数先全量脱敏，再按 UTF-8 字符边界安全截断 —— 跨截断边界凭据泄露 0 次。 |
| **安全输入与密码框守卫** | 检测到 `IsSecureEventInputEnabled()` 或 `AXSecureTextField`（角色/子角色及中英文敏感标签）时立即 Fail-Closed 拦截，读取 `kAXValueAttribute` 与截图之前必先校验。 |
| **自窗口排除与隐藏开关** | 单窗 `SCContentFilter` 严格排除本进程 PID；控制中心内置「系统截屏自动隐藏浮窗」开关，按需切换 `NSWindowSharingNone`。 |
| **AX 防卡死超时** | 所有 `AXUIElementSetMessagingTimeout` 与递归遍历截止时间统一收敛至 `<= 400ms`。 |
| **高危动作硬下限** | 拦截 `Cmd+Q` / `Cmd+W` / `AXCloseButton`、删除/格式化、支付转账与提权（`sudo`/`chmod`/`keychain`）。高危确认强制 `350ms` 显示武装后由鼠标指针点击，禁用语音及 `Enter`/`Space`。 |
| **凭据与模型授权隔离** | 钥匙串按网关地址保存密钥，切换地址会保留旧密钥。更换模型或服务商会重置网页自动授权。 |
| **崩溃防卡键兜底** | `InputLedger` 跟踪已按下修饰键与鼠标键，在取消 / Drop / Panic 时按 LIFO 逆序调用原生 `releaseKeys` 配对释放，且不依赖主线程避免死锁。 |

### 哪些数据会离开你的 Mac？

| 任务类型 | 处理方式与所需权限 |
| --- | --- |
| 启动本机应用 | 本地名称匹配，不截屏、不调用模型、无需 API Key。 |
| 语音听写（默认） | 需麦克风权限。Silero VAD 与 SenseVoice 全程本地运行；可选网关转写每次录音前单独确认。 |
| 公开网页查询 | 仅需辅助功能权限（无需屏幕录制）。向网关发送指令、本任务路径、标题、选中链接与脱敏摘要。 |
| 窗口指引与检查 | 需屏幕录制权限，仅截取你选中的单个窗口并发送脱敏后的 `ParentTitle > Name` 控件标签。 |
| QQ 音乐点歌 | 实验性功能。本机核对歌名、歌手与播放进度；可选原唱判断仅发送歌名与候选歌手列表。 |

---

## 快速开始

1. 按 **`⌃⌥Space`** 唤起悬浮胶囊。双击或右键点击 Kiki，或按 **`⌥↓`** 展开完整界面。
2. **离线零配置体验：** 点击展开首页的 **应用启动** 演练行，或直接输入 `打开计算器`（无需 API Key）。
3. **免键鼠语音操作：** 按 **`⌘D`** 开始说话。本机应用启动、QQ 音乐点歌及暂停/停止指令可直接语音执行；高危与桌面写入操作始终强制人工鼠标确认。
4. **体验旧入口自动回退：** 保持目标窗口未选中，[配置模型网关](#配置模型网关) 后粘贴：

```text
打开 https://github.com/rust-lang/rust/releases/tag/1.80.0，如果该版本已过时，请找到最新的正式稳定版 Rust 并打开详情页。
```

如需把核验后的证据原文与链接写入未保存文稿，在末尾追加 `然后在文本编辑中新建文稿，写入证据和链接`；如需完成后切换应用，追加 `最后切换到计算器`。

### 配置模型网关

KiteDive 默认连接兼容 OpenAI 接口的本地网关 `http://127.0.0.1:3425/v1`（需提供 `/models` 与 `/chat/completions`），远程地址强制 HTTPS。

- 在 **控制中心 → 进阶分工**（`⌘,`）中将 API Key 保存至 macOS 钥匙串。
- 可选择 Local、OpenAI、DeepSeek、OpenRouter 或 Ollama，也可以输入兼容的网关地址。「检查模型」会列出当前网关提供的模型。
- 为「主模型」「网页验收」「备用模型」分别选择服务商，填写对应的模型 ID。选择「默认」会沿用当前网关。绑定其他服务商后，可用该服务商的钥匙串按钮保存密钥。发送网页正文或窗口内容前，请核对确认页中的地址。
- 可单独设置云端语音转写和原唱判断的模型 ID、请求超时（5–300 秒）及系统代理。本机回环连接会绕过代理。
- 可通过 `OPENAI_BASE_URL` 覆盖默认地址；`OPENAI_API_KEY` 仅对匹配的 `BaseURL` 生效，切换网关地址后绝不泄露旧密钥。

---

## 命令行体检 `--doctor` 与 MCP 服务

<p align="center">
  <img src="assets/diagrams/mcp-voice-flow.svg" width="920" alt="KiteDive 受守卫 MCP 服务与常驻离线语音双流程图">
</p>

KiteDive 内置两个无界面（不启动 GUI 窗口）命令行模式：

```sh
# 只读离线环境体检（文本或 JSON 格式，全程零凭据输出）
/path/to/KiteDive.app/Contents/MacOS/KiteDive --doctor
/path/to/KiteDive.app/Contents/MacOS/KiteDive --doctor --json

# 本地 JSON-RPC 2.0 stdio MCP 服务（protocolVersion 2024-11-05）
/path/to/KiteDive.app/Contents/MacOS/KiteDive --mcp
```

### MCP 工具清单

| 工具名称 | 功能说明 |
| --- | --- |
| `kitedive_doctor` | 只读离线健康体检（权限、离线语音资产、脱敏网关状态）。 |
| `kitedive_list_windows` | 列出可见非敏感桌面窗口，敏感信息自动脱敏。 |
| `kitedive_observe` | 采集窗口元信息（默认省略原始 base64 图像），递增单调版本号 `version` 并签发 30 秒单次消费 `observation_uuid`；`SecureInput` 激活时 Fail-Closed 拒绝。 |
| `kitedive_act` | 执行 `point` / `click` / `scroll` / `type`。依次强制校验 `ObserveFirstGuard`（100% 拦截盲操作、重放、超期、目标错配与版本漂移）、V0.4.5 高危硬下限与 `SecureInput` 复核。 |

请仅将 `--mcp` 接入你信任的本地客户端。

---

## 系统架构

<p align="center">
  <img src="assets/diagrams/architecture.svg" width="920" alt="KiteDive v0.5.0 分层系统架构图">
</p>

KiteDive 坚持 **Rust + Tauri 2 + React** 单主进程与单一窄原生边界设计，避免过早拆分大量常驻守护进程：

```text
src/                      React 19 + TypeScript + CSS 悬浮胶囊、纯白控制中心与脱敏回放界面
src-tauri/src/
  main.rs                 任务编排、高危硬下限、轨迹记录、CLI 入口分发
  platform.rs             纯 Rust DesktopPlatform Trait + macOS 实现 + 非 macOS 占位
  model.rs                模型网关客户端、BaseURL 守卫、redact_before_truncate
  web.rs                  Accessibility 浏览器规划器、跨窗标签复用与证据验收
  music.rs                QQ 音乐解析器、D0 无标点改口拦截与 D 单次替换
  asr_worker.rs           常驻 KiteDiveASR --daemon 进程复用与崩溃单次重启
  voice_session.rs        InterimAsrGuard 与独立 VoiceBargeIn 插话状态机
  doctor.rs               只读离线体检采集与脱敏输出
  mcp_guard.rs            30s 单次 UUID v4 + 版本乐观锁
  mcp_server.rs           JSON-RPC 2.0 stdio MCP 服务端
  input_ledger.rs         LIFO 崩溃防卡键账本与全局 panic hook
src-tauri/native/
  Desktop.m               窗口管理、ScreenCaptureKit、AX 超时、ParentTitle > Name、releaseKeys
  Browser.inc             AXWebArea / 标签发现与 SecureInput Fail-Closed 读取
  WebDocument.inc         页面节点提取与信息流徽标证据
  Offline.c               sherpa-onnx SenseVoice 单句与 --daemon 常驻识别
  SpeechGate.c            Silero VAD 语音门控动态库
```

---

## 迭代路线图

基于项目文档 `iteration-roadmap.md`：

- **已完成（v0.5.0，构建 19）** — P0 安全与隐私硬下限（G/H/I-400ms）、P1 控制中心 / 脱敏回放 / 新手演练 / `--doctor`（I/J/K）、P2 `DesktopPlatform` Trait + `ObserveFirstGuard` + `--mcp` + `InputLedger`（K），以及 C/D/E/F 离线语音进阶与通用执行保护。已通过 **140/140** Rust 离线回归、**18/18** 原生 `web_document.m` 测试（`NSZombieEnabled=YES MallocScribble=1`）、`clang --analyze` 零警告及包内 `--doctor` / `--mcp` / `test-speech-gate.py` 实机验证。
- **下一步** — 基于冻结的 `v0.5.0` 构建补录三轮七项浏览器交互实测与 20 次真人麦克风点歌；覆盖多屏 1×/2× 焦点、慢网提示（`>8s`）、撤权重授与升级流程；具备条件后验证开发者签名与公证。
- **长期规划** — 基于已抽象的 `DesktopPlatform` Trait 补齐 Windows 原生实现（UIA / 截图 / 音频 / 热键 / 100%–200% DPI 缩放）。

---

## 从源码构建

环境要求：macOS 14+ SDK（Xcode Command Line Tools）、稳定版 Rust、Node.js 22.12+（推荐 24）。

```sh
git clone https://github.com/whitesmell/KiteDive.git
cd KiteDive
npm ci
npm run mac -- --dmg    # 构建 release/KiteDive.app、.zip 与 .dmg
open release/KiteDive.app
```

首次构建会自动通过 [`scripts/bundle-speech.sh`](scripts/bundle-speech.sh) 下载并校验 Silero VAD / SenseVoice 模型与 `sherpa-onnx` 运行库。离线回归验证：

```sh
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --offline --locked
```

---

## 开源协议

KiteDive 源码采用 [MIT License](LICENSE) 开源；由 [`scripts/bundle-speech.sh`](scripts/bundle-speech.sh) 下载的语音模型与运行库遵循其各自原始许可协议。
