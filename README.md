<p align="center">
  <img src="src-tauri/icons/icon.png" width="96" alt="KiteDive app icon">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

<h1 align="center">KiteDive</h1>

<p align="center">
  <strong>An open-source, privacy-first Skydive alternative for macOS — with offline voice, evidence-checked browsing, and a guarded MCP server.</strong>
</p>

<p align="center">
  <a href="https://github.com/whitesmell/KiteDive/releases/tag/v0.5.3"><img src="https://img.shields.io/badge/version-v0.5.3-096edc?style=flat-square" alt="Version v0.5.3"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B%20Apple%20Silicon-111827?style=flat-square&logo=apple&logoColor=white" alt="macOS 14+ Apple Silicon">
  <img src="https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%202%20%2B%20React-1e293b?style=flat-square" alt="Rust + Tauri 2 + React">
  <img src="https://img.shields.io/badge/voice-Silero%20VAD%20%2B%20SenseVoice%20Offline-059669?style=flat-square" alt="Offline voice">
  <img src="https://img.shields.io/badge/MCP-stdio%20%28--mcp%29-d97706?style=flat-square" alt="MCP stdio server">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-64748b?style=flat-square" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#screenshots">Screenshots</a> ·
  <a href="#highlights-in-v053">Highlights</a> ·
  <a href="#safety--privacy-hard-floor">Safety &amp; Privacy</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#cli-doctor--mcp-server">Doctor &amp; MCP</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#build-from-source">Build</a>
</p>

<p align="center">
  <img src="assets/screenshots/en/capsule-light.png" width="520" alt="KiteDive capsule with Kiki and a permissions prompt">
</p>

**[Download KiteDive v0.5.3 (DMG)](https://github.com/whitesmell/KiteDive/releases/download/v0.5.3/KiteDive-v0.5.3-macOS-arm64.dmg)** · macOS 14+ · Apple Silicon · [Release notes](https://github.com/whitesmell/KiteDive/releases/tag/v0.5.3) · [SHA-256](https://github.com/whitesmell/KiteDive/releases/download/v0.5.3/SHA256SUMS)

Build 22 adds menu bar shortcuts and a setup prompt below the capsule. Open the DMG and drag KiteDive into Applications. The app is ad hoc signed and has not been notarized by Apple, so macOS may block the first launch.

---

## Screenshots

KiteDive v0.5.3 in English. The permission states, replay and confirmation screens use sample data.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/en/home-quickstart.png" width="380" alt="Expanded home with Spotlight-style quick-start walkthrough rows"><br>
      <sub><b>Expanded Home &amp; Onboarding</b> — Spotlight-style quick starts (offline app launch, local voice, public web verification)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/en/replay-timeline.png" width="380" alt="Redacted task trajectory and evidence replay timeline"><br>
      <sub><b>Redacted Evidence Replay</b> — Step-by-step timeline with URL, verification quote, and zero screen recording</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/en/control-center-basic.png" width="380" alt="Pure-white ceramic Control Center Basic tab"><br>
      <sub><b>Control Center · Basic</b> — Live permission checks, SecureInput status, capture-privacy toggle, dock &amp; offline voice</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/en/control-center-advanced.png" width="380" alt="Pure-white ceramic Control Center Advanced tab"><br>
      <sub><b>Control Center · Routing</b> — Provider selection, request timeout and proxy settings</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="assets/screenshots/en/high-risk-confirm.png" width="380" alt="High-risk dark navy and amber anti-spoofing confirmation panel"><br>
  <sub><b>High-Risk Confirmation Guard</b> — Dark navy &amp; amber anti-spoofing surface, 350ms arming timer, pointer-only (voice &amp; Enter/Space blocked)</sub>
</p>

---

## Highlights in v0.5.3

- **Open the full view from the menu bar.** Select **Open Full View** or **Settings…** from the KiteDive menu. All five menu items follow the app language (English, Chinese or Japanese).
- **See what needs setup.** If Screen Recording, Accessibility or a remote primary model key is missing, click the prompt below the capsule to open Settings. Dismissing it shrinks the window immediately. Local loopback gateways such as Ollama work without a key.

- **Choose a provider for each role.** Keep planning on your local gateway and send verification to a separate service. Review the destinations before starting. If a fallback gateway cannot be initialized, KiteDive stops instead of sending the fallback model ID to the original provider.

- **Evidence-checked browser navigation** — Reads Chrome or Safari via macOS Accessibility (no screenshots required), follows links, recovers from stale or dead-end pages, reuses existing tabs across windows, and verifies quoted evidence against the live page before reporting completion.
- **Cross-app handoff & checkpoints** — Appends verified excerpts and source URLs into a new, unsaved TextEdit document with readback verification and optional final switch to Finder / Calculator / TextEdit. Disk checkpoints allow resuming interrupted web tasks within 5 minutes while a one-shot write guard prevents duplicate writes.
- **Persistent offline voice (`Silero VAD` + `SenseVoice`)** — Reusable `KiteDiveASR --daemon` worker loads ONNX once and serves warm local transcriptions (~17.6× faster on subsequent utterances). Supports hands-free local app launches, QQ Music playback, punctuated single-replacement corrections (Mandarin in-utterance corrections), and voice pause/stop controls.
- **General desktop execution guards** — Distinguishes unknown/truncated AX scans from inspected trees (blocking gateway uploads when incomplete), disambiguates duplicate controls as `ParentTitle > Name`, enforces a `<= 150ms` pre-write target-settle check (zero retry on drift), and verifies Finder sort column/direction or TextEdit readback after actions.
- **Read-only Control Center & redacted replay** — Pure-white ceramic dual-tab Control Center with direct permission rechecks, configurable screenshot-hiding (`NSWindowSharingNone`), amber desktop-write capsule badge, 3 onboarding walkthroughs (2 work with zero API key), and a frame-by-frame redacted task timeline.
- **Built-in offline diagnostics & guarded MCP server** — Run `--doctor` for zero-credential health checks or `--mcp` to expose a JSON-RPC 2.0 stdio server protected by `ObserveFirstGuard` (30s single-use observation UUID + version optimistic lock).

---

## Safety & Privacy Hard Floor

<p align="center">
  <img src="assets/diagrams/safety-pipeline.svg" width="920" alt="KiteDive Safety and Privacy Hard-Floor Pipeline">
</p>

KiteDive enforces security invariants in both native code and Rust before any payload leaves your Mac or any input is dispatched:

| Layer | Protection |
| --- | --- |
| **Outbound redaction** | `redact_before_truncate` scans and redacts `sk-*`, `Bearer`, `gh*`, `AKIA`, `AIza`, `xox*`, JWT, PEM keys, and sensitive URL/KV parameters *before* UTF-8 safe truncation — zero leakage across truncation boundaries. |
| **SecureInput & password guard** | Fail-Closed interception on `IsSecureEventInputEnabled()` and `AXSecureTextField` (role, subrole, and CN/EN sensitive labels) before reading any `kAXValueAttribute` or capturing pixels. |
| **Self-window exclusion** | Single-window `SCContentFilter` strictly skips KiteDive's own PID. Optional **Hide window from screenshots** toggle switches `composer.sharingType` to `NSWindowSharingNone`. |
| **AX anti-hang timeout** | Every `AXUIElementSetMessagingTimeout` and recursive traversal deadline is bounded to `<= 400ms`. |
| **High-risk hard floor** | Blocks `Cmd+Q` / `Cmd+W` / `AXCloseButton`, destructive deletes, payments, and privilege escalation (`sudo`/`chmod`/`keychain`). Confirmations require pointer clicks after a `350ms` arming timer — voice, `Enter`, and `Space` are blocked. |
| **Credential isolation** | Keychain entries are stored by gateway URL. Switching gateways preserves the previous key. Changing the model or provider resets automatic web consent. |
| **Crash-safe key release** | `InputLedger` tracks held modifier/mouse keys, releases in LIFO order on drop/panic/halt, and bridges directly to native `releaseKeys` without deadlocking the main thread. |

### What leaves your Mac?

| Task | Processing & permissions |
| --- | --- |
| Launch an app | Local name lookup. No screenshots, no model calls, no API key required. |
| Dictate (default) | Microphone access. Silero VAD + SenseVoice run locally. Optional gateway ASR asks before each recording. |
| Browse public pages | Accessibility only (no Screen Recording). Gateway receives the instruction, task path, titles, selected links, and redacted excerpts. |
| Inspect a window | Screen Recording captures the selected window. Gateway receives the image and redacted `ParentTitle > Name` control labels. |
| QQ Music playback | Experimental local track/artist/progress checks. Optional artist ranking sends only title + candidate artist names. |

---

## Quick Start

1. Press **`⌃⌥Space`** to show the capsule. Double-click or right-click Kiki, or press **`⌥↓`**, to open the full view.
2. **Try offline (no API key):** click **App Launch** in the quick-start list or type `open Calculator`.
3. **Dictate hands-free:** press **`⌘D`** to speak. Safe local app launches, QQ Music commands, and pause/stop run directly; high-risk or desktop-write commands always require manual pointer confirmation.
4. **Try a stale-link web query:** leave the target window unselected, [configure a gateway](#configure-a-model-gateway), and paste:

```text
Open https://github.com/rust-lang/rust/releases/tag/1.80.0.
If that release is out of date, find the latest stable Rust release and open its details.
```

You can also ask KiteDive to create a new unsaved TextEdit document with the verified excerpt and source URL, or switch to Finder, Calculator, or TextEdit after completion (see the [Chinese README](README.zh-CN.md) for the Mandarin trigger phrases).

### Configure a model gateway

KiteDive expects an OpenAI-compatible gateway at `http://127.0.0.1:3425/v1` by default (`/models` and `/chat/completions`). Remote endpoints must use HTTPS.

- Save your API key in macOS Keychain via **Control Center → Routing** (`⌘,`).
- Choose Local, OpenAI, DeepSeek, OpenRouter or Ollama, or enter a compatible URL. **Check models** lists IDs for the current gateway.
- For **Primary**, **Verifier** and **Fallback**, choose a provider and enter a model ID it offers. **Default** uses the current gateway. If you bind another provider, use its Keychain button to save its key. Check the listed destinations before sending page text or window content.
- You can also set the cloud transcription and track ranking model IDs, request timeout (5–300 seconds) and system proxy preference. Loopback connections bypass the proxy.
- Override the endpoint with `OPENAI_BASE_URL`; if set, `OPENAI_API_KEY` only applies to that matching base URL and is never leaked after switching endpoints.

---

## CLI: `--doctor` & MCP Server

<p align="center">
  <img src="assets/diagrams/mcp-voice-flow.svg" width="920" alt="KiteDive Guarded MCP Server and Persistent Offline Voice Flow">
</p>

KiteDive ships two headless CLI modes that launch no GUI window:

```sh
# Read-only offline diagnostics (human-readable or JSON, zero credentials printed)
/path/to/KiteDive.app/Contents/MacOS/KiteDive --doctor
/path/to/KiteDive.app/Contents/MacOS/KiteDive --doctor --json

# Local JSON-RPC 2.0 stdio MCP server (protocolVersion 2024-11-05)
/path/to/KiteDive.app/Contents/MacOS/KiteDive --mcp
```

### MCP Tools

| Tool | Description |
| --- | --- |
| `kitedive_doctor` | Read-only offline health report (permissions, local voice assets, redacted gateway status). |
| `kitedive_list_windows` | Lists visible non-sensitive desktop windows with secrets redacted. |
| `kitedive_observe` | Captures window metadata (omits raw base64 image), increments monotonic state `version`, and issues a 30s single-use `observation_uuid`. Fails closed when `SecureInput` is active. |
| `kitedive_act` | Executes `point`, `click`, `scroll`, or `type`. Enforces `ObserveFirstGuard` (blocks blind, replayed, expired, mismatched, or version-drifted calls), the V0.4.5 high-risk hard floor, and `SecureInput` recheck. |

Only connect MCP clients you trust with your window metadata.

---

## Architecture

<p align="center">
  <img src="assets/diagrams/architecture.svg" width="920" alt="KiteDive v0.5.0 Layered Architecture">
</p>

KiteDive intentionally keeps a lean **Rust + Tauri 2 + React** architecture with a single narrow native boundary rather than splitting into many background daemons:

```text
src/                      React 19 + TypeScript + CSS floating capsule, Control Center & Replay UI
src-tauri/src/
  main.rs                 Task orchestration, high-risk hard floor, trace replay, CLI dispatch
  platform.rs             Pure-Rust DesktopPlatform trait + macOS impl + non-macOS stubs
  model.rs                Gateway client, BaseURL guard, redact_before_truncate
  web.rs                  Accessibility-driven browser planner, tab reuse & evidence verifier
  music.rs                QQ Music parser, D0 unpunctuated & D punctuated correction guards
  asr_worker.rs           Persistent KiteDiveASR --daemon manager with crash recovery
  voice_session.rs        InterimAsrGuard & independent VoiceBargeIn state machine
  doctor.rs               Read-only offline diagnostic collector & formatter
  mcp_guard.rs            30s single-use UUID v4 + version optimistic lock
  mcp_server.rs           JSON-RPC 2.0 stdio MCP server
  input_ledger.rs         LIFO crash-safe key release + panic hook
src-tauri/native/
  Desktop.m               Windowing, ScreenCaptureKit, AX timeouts, ParentTitle > Name, releaseKeys
  Browser.inc             AXWebArea / tab discovery & SecureInput fail-closed reads
  WebDocument.inc         DOM node extraction & feed badge evidence
  Offline.c               sherpa-onnx SenseVoice single-shot & --daemon recognizer
  SpeechGate.c            Silero VAD speech gate dylib
```

---

## Roadmap

Based on `iteration-roadmap.md`:

- **Completed (v0.5.0, Build 19)** — P0 security & privacy hard floor (G/H/I-400ms), P1 Control Center / redacted replay / walkthroughs / `--doctor` (I/J/K), P2 `DesktopPlatform` trait + `ObserveFirstGuard` + `--mcp` + `InputLedger` (K), and offline voice & general execution guards (C/D/E/F). Verified by **140/140** Rust tests, **18/18** native `web_document.m` tests (`NSZombieEnabled=YES MallocScribble=1`), `clang --analyze` (0 warnings), and packaged smoke tests (`--doctor`, `--mcp`, `test-speech-gate.py`).
- **Next** — Live 3×7 browser benchmark & 20-trial human microphone verification on the frozen v0.5.0 build; multi-display 1×/2× focus, slow-network (>8s) notice, permission revoke/regrant & upgrade checks; developer signing/notarization when available.
- **Future** — Windows native implementation (UIA / capture / audio / hotkeys / 100%–200% DPI scaling) behind `DesktopPlatform`.

---

## Build from source

Requirements: macOS 14+ SDK (Xcode Command Line Tools), stable Rust, Node.js 22.12+ (24 recommended).

```sh
git clone https://github.com/whitesmell/KiteDive.git
cd KiteDive
npm ci
npm run mac -- --dmg    # builds release/KiteDive.app, .zip and .dmg
open release/KiteDive.app
```

The first build downloads and checksums the Silero VAD / SenseVoice models and `sherpa-onnx` libraries via [`scripts/bundle-speech.sh`](scripts/bundle-speech.sh). To run offline verification:

```sh
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --offline --locked
```

---

## License

KiteDive source code is released under the [MIT License](LICENSE). Speech models and runtime libraries downloaded by [`scripts/bundle-speech.sh`](scripts/bundle-speech.sh) retain their respective licenses.
