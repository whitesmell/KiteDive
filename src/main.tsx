import React, { useState, useEffect, useRef, useLayoutEffect } from "react";
import { createRoot } from "react-dom/client";
import {
  ArrowUp,
  AudioLines,
  Mic,
  MicOff,
  ChevronDown,
  ChevronLeft,
  Settings2,
  X,
  Check,
  MousePointer2,
  ScanEye,
  Square,
  RefreshCw,
  ChevronRight,
  Pause,
  Play,
  AppWindow,
  ShieldCheck,
  KeyRound,
  LoaderCircle,
  WifiOff,
  CornerDownLeft,
  Folder,
  FileText,
} from "lucide-react";
import "./style.css";
import { Kiki, useKiki } from "./Kiki";

type Win = { token: string; app: string; title: string; bundle: string };
type Info = {
  screen: boolean;
  ax: boolean;
  mic: boolean;
  base: string;
  env: boolean;
  shortcut: string;
};
type Session = {
  timing: string;
  phase: string;
  revision: number;
  route: string;
  step: number;
  level: number;
  voice: string;
  heard: boolean;
  note: string;
};
type Page = "home" | "windows" | "settings" | "consent" | "audio" | "web";
type Models = { main: boolean; backup: boolean; asr: boolean };
declare global {
  interface Window {
    __TAURI__?: {
      core: { invoke<T>(op: string, params: unknown): Promise<T> };
      window: { getCurrentWindow(): { startDragging(): Promise<void> } };
    };
  }
}
async function send<T = unknown>(op: string, data: unknown = {}): Promise<T> {
  if (!window.__TAURI__)
    throw new Error("请打开 KiteDive 桌面应用。浏览器无法访问你的窗口。");
  return window.__TAURI__.core.invoke<T>("request", { op, data });
}
function IconButton({
  label,
  children,
  click,
  klass = "",
}: {
  label: string;
  children: React.ReactNode;
  click: () => void;
  klass?: string;
}) {
  return (
    <button
      title={label}
      aria-label={label}
      className={"icon " + klass}
      onClick={click}
    >
      {children}
    </button>
  );
}
function Wave({ volume }: { volume: number }) {
  return (
    <div className="wave" aria-label="音量">
      {Array.from({ length: 29 }, (_, i) => (
        <i
          key={i}
          style={{
            height:
              5 +
              volume *
                (8 + 24 * Math.sin(i / 9) ** 2) *
                (0.3 + 0.7 * Math.abs(Math.cos(i * 1.8))),
          }}
        />
      ))}
    </div>
  );
}
function TargetIcon({ target }: { target?: Win }) {
  return target?.bundle === "com.apple.finder" ? (
    <Folder />
  ) : target?.bundle === "com.apple.TextEdit" ? (
    <FileText />
  ) : (
    <AppWindow />
  );
}
const first: Session = {
  timing: "",
  phase: "idle",
  revision: -1,
  note: "",
  level: 0,
  voice: "",
  heard: false,
  route: "",
  step: 0,
};
function App() {
  const [s, setS] = useState(first),
    [info, setInfo] = useState<Info>(),
    [models, setModels] = useState<Models>();
  const [page, setPage] = useState<Page>("home"),
    [target, setTarget] = useState<Win>(),
    [wins, setWins] = useState<Win[]>([]);
  const [text, setText] = useState(""),
    [execute, setExecute] = useState(true),
    [notice, setNotice] = useState(""),
    [loading, setLoading] = useState(false);
  const [cloud, setCloud] = useState(localStorage.getItem("voice") === "cloud"),
    [backup, setBackup] = useState(localStorage.getItem("backup") !== "off"),
    [rank, setRank] = useState(localStorage.getItem("rank") === "on");
  const [speed, setSpeed] = useState(
      Number(localStorage.getItem("speed")) || 700,
    ),
    [compact, setCompact] = useState(true);
  const root = useRef<HTMLDivElement>(null),
    field = useRef<HTMLInputElement>(null),
    input = useRef<HTMLTextAreaElement>(null),
    seen = useRef(-1);
  const [webAllowed,setWebAllowed]=useState(localStorage.getItem("webAllowed")==="on");
  const [muted, setMuted] = useState(false),
    [fold, setFold] = useState(false);
  const phase = s.phase,
    busy = ["observe", "plan", "act", "check"].includes(phase),
    paused = phase === "paused",
    listening = ["starting", "listen", "asr"].includes(phase),
    active =
      busy ||
      listening ||
      paused ||
      phase === "marked" ||
      phase === "launch" ||
      phase === "music";
  const launcher =
    /^(?:请帮我|帮我|请)?\s*(?:打开|启动|开一下|切换到|open |launch )\s*[\p{L}\p{N} +_·（）()-]+[。！!.]*$/u.test(
      text.trim(),
    );
  const music =
    /^(?:请帮我|帮我|请)?\s*(?:(?:打开|启动|切换到|开一下)\s*(?:我的|我|一下)?)?\s*[qｑ]\s*[qｑ]\s*(?:音乐|music)\s*[,，、。\s]*(?:然后|并|帮我)?\s*(?:播放|放一首|听)\s*.+/iu.test(
      text.trim(),
    );
  const pill = compact && page === "home";
  const folded =
    pill && fold && phase === "listen" && !s.heard && !s.voice && !text;
  useEffect(() => {
    if (phase !== "listen" || s.heard || s.voice || text || !pill) {
      setFold(false);
      return;
    }
    const timer = window.setTimeout(() => setFold(true), 8000);
    return () => window.clearTimeout(timer);
  }, [phase, s.heard, s.voice, text, pill]);
  const working = pill && (busy || phase === "launch" || phase === "music");
  const [slow, setSlow] = useState(false);
  const [keyWindow, setKeyWindow] = useState(() => document.hasFocus());
  useEffect(() => {
    setSlow(false);
    if (!working || phase !== "plan") return;
    const timer = window.setTimeout(() => setSlow(true), 8000);
    return () => clearTimeout(timer);
  }, [working, phase]);
  const showSlow = working && phase === "plan" && slow;
  const lastInstruction = useRef("");
  const mood = useKiki(phase, page, !!text, keyWindow, notice);
  const width = folded ? 96 : !pill ? 432 : text && !listening ? 430 : 320;
  const hint = phase === "listen" ? "" :
    phase === "starting" ? "正在启动语音…" :
    phase === "asr" ? "正在转写…" :
    working || ["error", "done", "ask"].includes(mood) ? notice || s.note :
    execute ? "Talk or type" : "Show me";
  const caption =
    notice ||
    (working || listening || phase === "idle" || (phase === "done" && !s.route)
      ? ""
      : s.note);
  const supported = ["com.apple.finder", "com.apple.TextEdit"].includes(
    target?.bundle || "",
  );
  const fail = (e: unknown) =>
    setNotice(String(e instanceof Error ? e.message : e));
  const call = async (op: string, data: unknown = {}) => {
    setNotice("");
    try {
      await send(op, data);
      return true;
    } catch (e) {
      fail(e);
      return false;
    }
  };
  const refresh = () => send<Info>("info").then(setInfo).catch(fail);
  const stop = async () => {
    setMuted(false);
    setFold(false);
    setCompact(true);
    setPage("home");
    await call("stop");
    (field.current ?? input.current)?.focus();
  };
  const go = (p: Page) => {
    setPage(p);
    setNotice("");
    setCompact(p === "home");
    if (p === "settings") void refresh();
  };
  useEffect(() => {
    void refresh();
    let disposed = false,
      timer = 0;
    const poll = async () => {
      try {
        const next = await send<Session>("state");
        if (!disposed && next.revision > seen.current) {
          seen.current = next.revision;
          setS(next);
          if (next.phase === "draft" && next.voice) {
            setText(next.voice);
            (field.current ?? input.current)?.focus();
          }
          if (next.phase === "paused") setCompact(false);
        }
      } catch (e) {
        if (!disposed) fail(e);
      } finally {
        if (!disposed) timer = window.setTimeout(poll, 130);
      }
    };
    void poll();
    const focus = () => {
      setKeyWindow(true);
      void refresh();
    };
    const blur = () => setKeyWindow(false);
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
    return () => {
      disposed = true;
      clearTimeout(timer);
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", blur);
    };
  }, []);
  useLayoutEffect(() => {
    const el = root.current!;
    if (pill) {
      void send("layout", {
        height: folded ? 80 : showSlow ? 90 : 56,
        width,
        working: true, // Transparent corners leave room for ears and paws.
      }).catch(() => {});
      return;
    }
    let h = 0;
    const obs = new ResizeObserver(() => {
      const height = Math.ceil(el.getBoundingClientRect().height);
      if (h !== height) {
        h = height;
        void send("layout", { height, width }).catch(() => {});
      }
    });
    obs.observe(el);
    return () => obs.disconnect();
  }, [width, pill, working, showSlow, folded]);
  useEffect(() => {
    const note = pill ? caption : "";
    void send("caption", {
      note,
      working: listening,
    }).catch(() => {});
    if (!note || !["done", "draft"].includes(phase)) return;
    const timer = window.setTimeout(
      () => void send("caption", { note: "" }).catch(() => {}),
      3400,
    );
    return () => clearTimeout(timer);
  }, [caption, pill, phase, listening]);
  const list = async () => {
    if (active) await stop();
    go("windows");
    setLoading(true);
    await refresh();
    try {
      setWins((await send<{ windows: Win[] }>("list")).windows);
    } catch (e) {
      fail(e);
    } finally {
      setLoading(false);
    }
  };
  const key = async () => {
    if (await call("key")) {
      setModels(undefined);
      await refresh();
    }
  };
  const detect = async () => {
    setLoading(true);
    setNotice("");
    setModels(undefined);
    try {
      setModels(await send<Models>("detect"));
    } catch (e) {
      fail(e);
    } finally {
      setLoading(false);
    }
  };
  const startWeb = async () => {
    if (await call("web", {instruction:text.trim(), execute, consent:true})) {
      setText("");
      go("home");
      (field.current ?? input.current)?.blur();
    }
  };
  const request = async () => {
    if (phase === "launch" || phase === "music" || busy || listening) return;
    lastInstruction.current = text.trim();
    if (!target && execute && !music &&
        /浏览器|上网|网页|网站|官网|查找|查看|搜索|搜一下|查一下|最新|检索|https:\/\/|\b(browser|chrome|safari|search|latest|look up|browse)\b/i.test(text)) {
      if (webAllowed) await startWeb();
      else go("web");
      return;
    }
    if (music || (launcher && !target)) {
      if (!execute) {
        setNotice("指引模式不会启动应用。切换到「执行」后按回车即可本机打开。");
        return;
      }
      if (await call("launch", { instruction: text.trim(), execute: true, rank })) {
        setText("");
        setCompact(true);
        (field.current ?? input.current)?.blur();
      }
      return;
    }
    if (!target) {
      await list();
      return;
    }
    if (!text.trim()) {
      input.current?.focus();
      return;
    }
    if (!info?.screen || (execute && !info?.ax)) {
      go("settings");
      setNotice("请先允许本次任务需要的系统权限。");
      return;
    }
    go("consent");
  };
  const start = async () => {
    if (!target) return;
    go("home");
    input.current?.blur();
    if (
      await call("start", {
        token: target.token,
        instruction: text.trim(),
        execute,
        backup,
        speed,
      })
    ) {
      setCompact(true);
      setText("");
    }
  };
  const voice = async () => {
    if (listening) {
      await stop();
      if (phase === "listen") setMuted(true);
      return;
    }
    setMuted(false);
    if (active) await stop();
    if (phase === "draft" && text === s.voice) setText("");
    lastInstruction.current = "";
    if (cloud) {
      go("audio");
      return;
    }
    setCompact(true);
    await call("voice", { cloud: false, execute, rank });
  };
  useEffect(() => {
    function keys(e: KeyboardEvent) {
      if (e.isComposing) return;
      if (phase === "listen" && e.key === "Enter" && !text) {
        e.preventDefault();
        void call("finish");
        return;
      }
      if (e.altKey && e.key === "ArrowDown" && pill && !active) {
        e.preventDefault();
        setCompact(false);
        return;
      }
      if (e.metaKey && e.key === "," && !active) {
        e.preventDefault();
        go("settings");
        return;
      }
      if (e.key === "Escape" && page !== "home") {
        go("home");
        return;
      }
      if (e.metaKey && e.key.toLowerCase() === "d" && page === "home") {
        e.preventDefault();
        void voice();
      }
    }
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });
  const back = (
    <IconButton label="返回" click={() => go("home")}>
      <ChevronLeft />
    </IconButton>
  );
  const title = {
    settings: "偏好设置",
    windows: "选择一个窗口",
    consent: execute ? "确认本次操作" : "确认发送窗口画面",
    audio: "网关语音转写",
    web: "浏览器只读查询",
    home: "KiteDive",
  }[page];
  const controls = (
    <>
      {busy && (
        <IconButton label="暂停" click={() => void call("pause")}>
          <Pause />
        </IconButton>
      )}
      {paused && (
        <button
          className="continue"
          onClick={() => {
            void call("resume");
            setCompact(true);
          }}
        >
          <Play />
          继续
        </button>
      )}
      {active && (
        <IconButton
          label={phase === "marked" ? "清除标注" : "停止"}
          klass="halt"
          click={() => void stop()}
        >
          <Square size={13} fill="currentColor" />
        </IconButton>
      )}
    </>
  );
  const permissions = (kind: string, label: string, allowed: boolean) => (
    <button
      className="row"
      onClick={() =>
        allowed ? void refresh() : void call("access", { kind }).then(refresh)
      }
    >
      <span>{label}</span>
      {allowed ? (
        <span className="ok">
          <Check />
          已允许
        </span>
      ) : (
        <span className="link">
          前往授权
          <ChevronRight />
        </span>
      )}
    </button>
  );
  const setting = (
    key: string,
    on: boolean,
    change: (v: boolean) => void,
    label: string,
  ) => (
    <button
      className="row"
      role="switch"
      aria-checked={on}
      onClick={() => {
        change(!on);
        localStorage.setItem(
          key,
          !on ? (key === "voice" ? "cloud" : "on") : "off",
        );
      }}
    >
      <span>{label}</span>
      <i className={on ? "switch yes" : "switch"} />
    </button>
  );
  const drag = (e: React.MouseEvent) => {
    if (e.button === 0 && !(e.target as HTMLElement).closest("button"))
      void window.__TAURI__?.window.getCurrentWindow().startDragging();
  };
  return (
    <div className={pill ? "launcher" : "shell"} ref={root}>
      {folded ? (
        <div className="listeningBadge">
          <button
            aria-label="Expand voice input"
            onClick={() => setFold(false)}
          >
            <Kiki mood="listen" />
          </button>
          <div className="pill bar">
            Listening
            <IconButton
              label="Stop KiteDive"
              klass="halt"
              click={() => void stop()}
            >
              <Square fill="currentColor" />
            </IconButton>
          </div>
        </div>
      ) : pill ? (
        <>
          <div
            className={keyWindow ? "pill bar key" : "pill bar"}
            onContextMenu={(e) => {
              e.preventDefault();
              setCompact(false);
            }}
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) drag(e);
            }}
          >
            <Kiki mood={mood} />
            {working && <LoaderCircle className="spin progress" aria-label="正在执行" />}
            <div className="entry">
              {phase === "listen" && !text && <Wave volume={s.level} />}
              <input
                ref={field}
                aria-label="Instructions"
                aria-description="右键或按 ⌥↓ 展开选项"
                autoFocus
                autoComplete="off"
                placeholder={hint}
                title={hint}
                onFocus={() => setKeyWindow(document.hasFocus())}
                onPointerDown={() => {
                  if (!active && ["done", "error", "ask"].includes(phase)) void call("stop");
                }}
                value={text}
                maxLength={1000}
                onChange={(e) => {
                  setMuted(false);
                  if (phase !== "idle") void call("stop");
                  setText(e.target.value);
                  setNotice("");
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                    e.preventDefault();
                    void request();
                  }
                }}
              />
            </div>
            {mood === "done" && <Check className="success" aria-label="已完成" />}
            {phase === "error" && !text && lastInstruction.current && (
              <IconButton label="恢复上次指令，确认后重试" click={() => {
                setText(lastInstruction.current);
                void call("stop");
                field.current?.focus();
              }}>
                <RefreshCw />
              </IconButton>
            )}
            {!active && text.trim() && (
              <IconButton label="提交任务" klass="send" click={() => void request()}>
                <ArrowUp />
              </IconButton>
            )}
            {!working && phase !== "asr" && (
              <IconButton
                label={
                  phase === "starting"
                    ? "Cancel voice connection"
                    : listening
                      ? "Mute microphone"
                      : muted
                        ? "Unmute microphone"
                        : "Speak to KiteDive"
                }
                click={() => void voice()}
              >
                {phase === "starting" ? <LoaderCircle className="spin" /> :
                  muted ? <MicOff /> : <Mic />}
              </IconButton>
            )}
            {((active && phase !== "starting") || muted) && (
              <IconButton
                label="Stop KiteDive"
                klass="halt"
                click={() => void stop()}
              >
                <Square fill="currentColor" />
              </IconButton>
            )}
            <span className="sr" role="status">
              {caption || (phase === "done" ? s.note : "")}
            </span>
          </div>
          {showSlow && (
            <button
              className="connection"
              aria-label="Dismiss Slow connection"
              onClick={() => setSlow(false)}
            >
              <WifiOff /> Slow connection
            </button>
          )}
        </>
      ) : (
        <>
          <header onMouseDown={drag}>
            {page !== "home" && back}
            <Kiki mood={mood} />
            <strong>{title}</strong>
            {page === "home" && (
              <>
                <IconButton label="收起选项" click={() => setCompact(true)}>
                  <ChevronDown />
                </IconButton>
                {info?.shortcut && <kbd>{info.shortcut}</kbd>}
                <div className="space" />
                {!active && (
                  <IconButton label="偏好设置" click={() => go("settings")}>
                    <Settings2 />
                  </IconButton>
                )}
                <IconButton
                  label="停止并收起"
                  click={() => {
                    void call("hide");
                    setCompact(false);
                  }}
                >
                  <X />
                </IconButton>
              </>
            )}
          </header>
          {page === "home" && (
            <>
              <div className="compose">
                {listening ? (
                  <div className="audio">
                    <AudioLines />
                    <Wave volume={s.level} />
                    <span>
                      {phase === "asr"
                        ? "转写中"
                        : cloud
                          ? "网关录音"
                          : "本机聆听"}
                    </span>
                  </div>
                ) : (
                  <textarea
                    autoFocus
                    ref={input}
                    rows={2}
                    maxLength={1000}
                    aria-label="任务指令"
                    placeholder={
                      execute
                        ? "输入指令，例如「打开 QQ 音乐」"
                        : "想让我指给你看什么？"
                    }
                    value={text}
                    onFocus={() => {
                      if (busy) void call("pause");
                    }}
                    onChange={(e) => {
                      setText(e.target.value);
                      if (phase !== "idle") void call("stop");
                      setNotice("");
                    }}
                    onKeyDown={(e) => {
                      if (
                        e.key === "Enter" &&
                        !e.shiftKey &&
                        !e.nativeEvent.isComposing
                      ) {
                        e.preventDefault();
                        void request();
                      }
                    }}
                  />
                )}
                <div className="tools">
                  <button className="target" onClick={() => void list()}>
                    <TargetIcon target={target} />
                    <span>
                      {target
                        ? target.app +
                          (target.title ? " · " + target.title : "")
                        : "选择窗口"}
                    </span>
                    <ChevronDown />
                  </button>
                  <div className="space" />
                  {!busy && phase !== "asr" && (
                    <IconButton
                      label={listening ? "结束录音" : "语音输入 ⌘D"}
                      klass={listening ? "mic-on" : ""}
                      click={() => void voice()}
                    >
                      {listening ? <Check /> : <Mic />}
                    </IconButton>
                  )}
                  {active ? (
                    controls
                  ) : (
                    <IconButton
                      label="提交任务"
                      klass="send"
                      click={() => void request()}
                    >
                      <ArrowUp />
                    </IconButton>
                  )}
                </div>
              </div>
              <footer>
                <div className="modes">
                  {[false, true].map((x) => (
                    <button
                      key={String(x)}
                      disabled={active}
                      className={x === execute ? "selected" : ""}
                      onClick={() => {
                        setExecute(x);
                        setNotice("");
                        if (phase !== "idle") void call("stop");
                      }}
                    >
                      {x ? <MousePointer2 /> : <ScanEye />}
                      {x ? "执行" : "指引"}
                    </button>
                  ))}
                </div>
                <span className="footnote">
                  {launcher && !target && execute
                    ? "本机打开 · 不发送画面"
                    : active
                      ? "双击 Esc 停止"
                      : execute
                        ? "仅限已授权控件"
                        : "只标注，不操作"}
                </span>
              </footer>
              {s.note && !notice && (
                <div role="status" className={"status " + phase}>
                  {busy && <LoaderCircle className="spin" />}
                  <span>{listening && s.voice ? s.voice : s.note}</span>
                  {s.step > 0 && <small>第 {s.step} 步</small>}
                </div>
              )}
              {execute && target && !supported && (
                <div className="notice">
                  执行模式支持 Finder 与文本编辑。当前窗口可用指引。
                </div>
              )}
            </>
          )}
          {page === "windows" && (
            <section>
              <p>只读取你选中的窗口。任务开始前可再次确认。</p>
              {!info?.screen && permissions("screen", "屏幕录制", false)}
              <div className="scroll">
                {target && (
                  <button
                    className="choice"
                    onClick={() => {
                      setTarget(undefined);
                      go("home");
                      void call("stop");
                    }}
                  >
                    <X />
                    <div>
                      <strong>取消选窗</strong>
                      <span>返回本机应用启动</span>
                    </div>
                  </button>
                )}
                {wins.map((w) => (
                  <button
                    key={w.token}
                    className="choice"
                    onClick={() => {
                      setTarget(w);
                      if (
                        !["com.apple.finder", "com.apple.TextEdit"].includes(
                          w.bundle,
                        )
                      )
                        setExecute(false);
                      void call("stop");
                      go("home");
                      setTimeout(() => input.current?.focus(), 50);
                    }}
                  >
                    <TargetIcon target={w} />
                    <div>
                      <strong>{w.app}</strong>
                      <span>{w.title || "未命名窗口"}</span>
                    </div>
                    {target?.token === w.token ? <Check /> : <ChevronRight />}
                  </button>
                ))}
                {!wins.length && !loading && (
                  <p>没有可选窗口，请打开 Finder 后刷新。</p>
                )}
              </div>
              <button className="row link" onClick={() => void list()}>
                <span>刷新窗口</span>
                <RefreshCw className={loading ? "spin" : ""} />
              </button>
            </section>
          )}
          {page === "settings" && (
            <section className="prefs">
              {s.timing && (
                <>
                  <h4>本次任务 · 启动后累计耗时</h4>
                  <p>{s.timing}</p>
                </>
              )}
              <h4>系统访问</h4>
              <div className="group">
                {permissions("screen", "屏幕录制", !!info?.screen)}
                {permissions("ax", "设备控制和数据访问", !!info?.ax)}
                <button
                  className="row"
                  onClick={() => void call("shortcut").then(refresh)}
                >
                  唤起快捷键
                  <span>
                    {info?.shortcut} <RefreshCw />
                  </span>
                </button>
              </div>
              <h4>模型网关</h4>
              <div className="group">
                <button className="row" onClick={() => void key()}>
                  <span>
                    <KeyRound />
                    {info?.env ? "使用环境密钥" : "设置钥匙串密钥"}
                  </span>
                  <ChevronRight />
                </button>
                <button className="row" onClick={() => void detect()}>
                  <span className="address">{info?.base}</span>
                  <span className="link">
                    {loading ? "检测中" : "检查模型"}
                    <RefreshCw className={loading ? "spin" : ""} />
                  </span>
                </button>
                {models && (
                  <p className="result">
                    {["Terra", "DeepSeek", "Astra"].map((name, i) => (
                      <span key={name}>
                        {name}{" "}
                        {[models.main, models.backup, models.asr][i]
                          ? "✓"
                          : "缺失"}
                      </span>
                    ))}
                  </p>
                )}
                {setting("backup", backup, setBackup, "允许 DeepSeek 备用路由")}
              </div>
              <h4>语音与操作</h4>
              <div className="group">
                {setting("voice", cloud, setCloud, "网关转写 · GPT-6.3 Astra")}
                {setting("rank", rank, setRank, "网关判断原唱 · 发送歌名和候选歌手")}
                {setting("webAllowed", webAllowed, setWebAllowed, "允许网页查询自动发送至网关")}
                <div className="row">
                  动作节奏
                  <div className="modes">
                    {[1200, 700, 300].map((x, i) => (
                      <button
                        key={x}
                        className={speed === x ? "selected" : ""}
                        onClick={() => {
                          setSpeed(x);
                          localStorage.setItem("speed", String(x));
                        }}
                      >
                        {["慢速", "均衡", "快速"][i]}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="row">
                  停靠位置
                  <div className="modes">
                    {[-1, 0, 1].map((x) => (
                      <button
                        key={x}
                        onClick={() =>
                          void call("layout", {
                            height: root.current?.offsetHeight,
                            anchor: x,
                          })
                        }
                      >
                        {["靠左", "居中", "靠右"][x + 1]}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
              <p>
                默认本机识别。执行模式下，明确的 QQ
                音乐点歌口令会直接播放，其他内容先转为草稿。网关转写每次录音前单独确认。
              </p>
              <button
                className="row"
                onClick={() => {
                  go("home");
                  lastInstruction.current = "";
                  void call("voice", { file: true, execute, rank });
                }}
              >
                本机识别 WAV 语音指令… <FileText />
              </button>
            </section>
          )}
          {page === "web" && (
            <section>
              <blockquote>{text}</blockquote>
              <p>在本机跨窗口匹配目标标签。指令、任务路径、目标页标题、链接和部分正文会发到 {info?.base} 用于规划和验收。网关可能转发给模型。仅用于公开网页。</p>
              <p className="scope"><ShieldCheck />移动鼠标或滚动不会停止查询。双击 Esc 或点击停止可接管。</p>
              <div className="group">{setting("webAllowed",webAllowed,setWebAllowed,"以后自动执行网页查询")}</div>
              <button className="primary" onClick={()=>void startWeb()}>开始查询<CornerDownLeft /></button>
            </section>
          )}
          {page === "consent" && (
            <section>
              <div className="review">
                <TargetIcon target={target} />
                <strong>{target?.app}</strong>
                <span>{target?.title}</span>
              </div>
              <blockquote>{text}</blockquote>
              <p>
                将向 {info?.base}{" "}
                发送所选窗口的画面、控件名称及指令。网关可能转发给 GPT-6.1 Terra
                {backup ? " 或 DeepSeek" : ""}。请先隐藏敏感内容。
              </p>
              <p className="scope">
                <ShieldCheck />
                {execute
                  ? "本次允许受限操作。移动鼠标暂停。"
                  : "仅允许标注，绝不操作窗口。"}
              </p>
              <button
                className="primary"
                disabled={execute && !supported}
                onClick={() => void start()}
              >
                {execute ? "允许本次执行" : "开始指引"}
                <CornerDownLeft />
              </button>
            </section>
          )}
          {page === "audio" && (
            <section>
              <p>
                将本段语音发至 {info?.base} 的 GPT-6.3 Astra 转写。最多 18
                秒，停顿后自动结束。
                {execute
                  ? "明确的 QQ 音乐点歌口令会直接播放，其他内容先转为草稿。"
                  : "转写后先生成草稿。"}
              </p>
              <button
                className="primary"
                onClick={() => {
                  go("home");
                  void call("voice", { cloud: true, execute, rank });
                }}
              >
                <Mic />
                允许录制并转写
              </button>
            </section>
          )}
          {notice && (
            <div role="alert" className="notice">
              {notice}
            </div>
          )}
        </>
      )}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
