<p align="center"><img src="src-tauri/icons/icon.png" width="96" alt="KiteDive app icon"></p>

**English** · [简体中文](README.zh-CN.md)

# KiteDive

**An open-source Skydive alternative for Apple Silicon Macs.** KiteDive follows links in Chrome or Safari, checks quotes against the source text and leaves the page open for you to review. You can also dictate commands and launch apps offline.

**macOS 14+** · **Apple Silicon** · Chinese UI · [MIT](LICENSE)

**[Download KiteDive v0.3.0 for Apple Silicon (.dmg)](https://github.com/whitesmell/KiteDive/releases/download/v0.3.0/KiteDive-v0.3.0-macOS-arm64.dmg)** · [Release notes](https://github.com/whitesmell/KiteDive/releases/tag/v0.3.0) · [SHA-256](https://github.com/whitesmell/KiteDive/releases/download/v0.3.0/SHA256SUMS)

Open the disk image and drag **KiteDive** into **Applications**. The app includes offline speech models. This preview is ad hoc signed and has not been notarized by Apple, so macOS may block the first launch.

[Quick start](#quick-start) · [Browser example](#try-a-stale-link) · [Privacy](#what-leaves-your-mac) · [Build](#build-from-source)

## v0.4.5 development preview

These features are in local development. The public source and v0.3.0 download do not include them yet.

- **Take a quote to TextEdit.** Append `然后在文本编辑中新建文稿，写入证据和链接` to the browser example below. Confirm **查询并新建文稿** to put the checked passage and source URL in a new, unsaved document. KiteDive reads the text back to check the result.
- **Resume a web task.** Choose **暂停任务**, then **继续** within five minutes. KiteDive rechecks the browser document and skips completed steps. It blocks recovery after dispatching a desktop write to avoid duplicate input.
- **Connect an MCP client.** The local stdio server (`--mcp`) offers diagnostics, window listing, observation and guarded actions. An action requires a single-use observation token valid for 30 seconds. Only connect clients you trust with window content.
- **Check your setup.** Run the app executable with `--doctor` to inspect permissions and offline speech components. Preferences now let you choose separate models for primary tasks, web verification and fallback.

## Quick start

1. Press **Control–Option–Space** to show the floating bar. Press **Option–Down** and select **执行** (Execute).
2. Type `open Calculator` or `打开计算器`, matching the app name on your Mac. This works without an API key.
3. Press **Command–D** to dictate. The packaged app uses Silero VAD and SenseVoice locally. Most transcripts become editable drafts. In Execute mode, a recognized QQ Music request can run immediately.
4. For the web example, [configure your gateway](#configure-a-model-gateway), grant Accessibility access and leave the target window unselected. Paste the request and review the data disclosure before starting.

## Try a stale link

> Open https://github.com/rust-lang/rust/releases/tag/1.80.0. If that release is out of date, find the latest stable Rust release and open its details.

KiteDive reads the browser through macOS Accessibility. The model chooses a link from the page, and KiteDive checks the link again before opening it. If a new release appears at the top of the list, it can read the list again and revise its choice. If a path fails, it can return to a previous page or try a planned alternative on the same site.

Before reporting success, KiteDive checks that the quoted evidence appears on the final page. You can inspect the version and release date yourself. A matching quote alone cannot prove which release is newest.

- **Keep working.** Switch to another app while a read-only query runs. Changing the target page or editing it can stop the query.
- **Take over.** Click Stop or press Esc twice. Stopping cannot undo actions already sent to macOS.
- **Know the limits.** Each query allows up to seven navigations, two replans and two route changes within 100 seconds. The browser agent cannot fill forms or execute shell commands.

## What leaves your Mac?

| Task | Processing and permissions |
| --- | --- |
| Launch an app | Local name lookup. No screenshots or model calls. |
| Dictate | Requires microphone access. Audio stays local by default. Optional gateway transcription asks before each recording. |
| Browse public pages | Accessibility provides page content without Screen Recording. The gateway receives the request, navigation history for this task, page titles, selected links and text excerpts. |
| Ask about a window | Screen Recording captures the selected window. The gateway receives that image and control labels. Accessibility enables supported actions. |
| Play music in QQ Music | Experimental. Local checks compare the track, artist and playback progress. Optional artist selection sends the song title and candidate artists to the gateway. |

Use public pages and move sensitive content out of view. Signed-in sites may show personal information. The gateway may forward requests to a model provider. General window actions are currently limited to selected Finder controls and typing into blank TextEdit documents.

### Configure a model gateway

KiteDive expects a gateway at `http://127.0.0.1:3425/v1` by default. Bring your own service with `/models` and `/chat/completions` endpoints. Check the [model IDs](src-tauri/src/model.rs) against your gateway before running a query. Remote endpoints require HTTPS.

Press **Command–Comma** to save a key in macOS Keychain and check model availability. To override the endpoint, set `OPENAI_BASE_URL` in your shell and launch `release/KiteDive.app/Contents/MacOS/KiteDive` from that shell. If set, `OPENAI_API_KEY` takes precedence over Keychain.

## Build from source

Install Xcode Command Line Tools with a macOS 14+ SDK, stable Rust, and Node.js 22.12+ (24 recommended).

```sh
git clone https://github.com/whitesmell/KiteDive.git
cd KiteDive
npm ci
npm run mac
open release/KiteDive.app
```

The first build downloads and checksums the speech models and runtime libraries. The app is locally signed and has not been notarized. Use `npm run mac -- --dmg` to build a disk image or `npm test` to build the frontend and run the default Rust tests.

## Local development notes

Routine iterations increment the patch version within 0.4.x. Advancing to 0.5 requires a significant capability milestone with documented acceptance results.

Use **暂停任务** and **继续** to pause a web task and resume it within five minutes. KiteDive checks the document again before continuing. Interrupting a desktop write stops the operation. To request an app switch after a web query or draft, append “最后切换到计算器”, “最后切换到访达” or “最后切换到文本编辑”. Review the destination before confirming.

The app keeps up to four successful entry plans in memory for five minutes. Each run reads the page again. During web-to-editor handoff, movement and scrolling alone do not cancel a task. Click, type, press Esc twice or use Stop to take over. A temporary gateway failure can switch the rest of that task to the configured fallback.

The local build supports separate primary, web verification and fallback model IDs in Preferences. Use **检查模型** to list gateway models. Settings apply to the next task. After an interruption or app restart, resubmit the same web query within five minutes to reuse its checkpoint when the original browser document still matches; once a desktop write is dispatched, recovery is blocked to prevent duplicate writes.

To request an unsaved TextEdit draft, append “然后在文本编辑中新建文稿，写入证据和链接” to a public web query. Confirm **查询并新建文稿** to transfer a verified excerpt and its URL. This action requires Accessibility access. The app checks the new empty window and reads the result back. It never retries an uncertain write automatically.

## License

KiteDive source code is available under the [MIT License](LICENSE). The models and libraries downloaded by the [speech packaging script](scripts/bundle-speech.sh) retain their respective licenses.
