import React, { useState, useEffect, useRef, useLayoutEffect } from "react";
import { createRoot } from "react-dom/client";
import {
  ArrowRight,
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
  AlertTriangle,
  History,
  SlidersHorizontal,
  Cpu,
  Globe,
  Rocket,
  ChevronUp,
  Link2,
} from "lucide-react";
import "./style.css";
import { Kiki, useKiki } from "./Kiki";

type Win = { token: string; app: string; title: string; bundle: string };
type Info = {
  screen: boolean;
  ax: boolean;
  mic: boolean;
  secureInput?: boolean;
  hideFromCapture?: boolean;
  base: string;
  env: boolean;
  shortcut: string;
};
type TraceEntry = {
  atMs: number;
  phase: string;
  stage: string;
  note: string;
  url?: string;
  reason?: string;
  quote?: string;
};
type Recovery = {
  instruction: string;
  address: string;
  draft: boolean;
  activate: string;
  backup: boolean;
  models: { primary: string; verifier: string; fallback: string };
  remainingSecs: number;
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
  writing?: boolean;
  trace?: TraceEntry[];
  recovery?: Recovery | null;
};
type Page =
  | "home"
  | "windows"
  | "settings"
  | "consent"
  | "audio"
  | "web"
  | "recover"
  | "replay";
type SettingsTab = "basic" | "advanced";
type Models = { ids: string[] };
const defaults = {primary:"auto/gpt-6.1-terra",verifier:"auto/gpt-6.1-terra",fallback:"deepseek/deepseek-v4-flash"};
const roles = ["primary","verifier","fallback"] as const;
const validModel = (s:string) => /^(?!sk-)[\w.:/-]{1,128}$/.test(s);
function formatModelLabel(id: string): { main: string; sub: string } {
  const raw = (id.includes("/") ? id.split("/").pop() : id) || id;
  const parts = raw
    .split(/[-_]+/)
    .filter(Boolean)
    .map((p) => {
      const lower = p.toLowerCase();
      if (lower === "gpt") return "GPT";
      if (lower === "deepseek") return "DeepSeek";
      if (lower === "claude") return "Claude";
      if (lower === "gemini") return "Gemini";
      if (lower === "qwen") return "Qwen";
      if (/^v\d/.test(lower)) return lower.toUpperCase();
      return p.charAt(0).toUpperCase() + p.slice(1);
    });
  if (parts.length <= 2) return { main: parts.join(" "), sub: "" };
  return { main: parts.slice(0, -1).join(" "), sub: parts[parts.length - 1] };
}
function SparkleMark() {
  return (
    <svg
      className="ag-sparkle"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="ag-sparkle-grad" x1="2" y1="2" x2="22" y2="22" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#60a5fa" />
          <stop offset="45%" stopColor="#34d399" />
          <stop offset="75%" stopColor="#fbbf24" />
          <stop offset="100%" stopColor="#f87171" />
        </linearGradient>
      </defs>
      <path
        d="M12 2C12.9 7.6 16.4 11.1 22 12C16.4 12.9 12.9 16.4 12 22C11.1 16.4 7.6 12.9 2 12C7.6 11.1 11.1 7.6 12 2Z"
        fill="url(#ag-sparkle-grad)"
      />
    </svg>
  );
}
const HIGH_RISK_ARM_MS = 350;
type HighRiskConfirm = {
  highRiskConfirmed: true;
  confirmationMethod: "pointer";
  armedMs: number;
  fromVoice: false;
};
const WEB_QUERY_RE =
  /浏览器|上网|网页|网站|官网|查找|查看|搜索|搜一下|查一下|最新|检索|https:\/\/|\b(browser|chrome|safari|search|latest|look up|browse)\b/i;
const LAUNCHER_RE =
  /^(?:请帮我|帮我|请)?\s*(?:打开|启动|开一下|切换到|open |launch )\s*[\p{L}\p{N} +_·（）()-]+[。！!.]*$/u;
const MUSIC_RE =
  /^(?:请帮我|帮我|请)?\s*(?:(?:打开|启动|切换到|开一下)\s*(?:我的|我|一下)?)?\s*[qｑ]\s*[qｑ]\s*(?:音乐|music)\s*[,，、。\s]*(?:然后|并|帮我)?\s*(?:播放|放一首|听)\s*.+/iu;
function analyzeInstruction(raw: string) {
  const trimmed = raw.trim();
  const transfer = trimmed.match(
    /^([\s\S]+?)(?:然后|接着|随后|再|[。，；\n])\s*(?:在|用|打开|切换到)?\s*(?:文本编辑|TextEdit)\s*(?:中|里)?新建[^。；\n]*(?:写入|填入|输入|粘贴|记录)/i,
  );
  const draft = !!transfer && !/(?:不要|无需|禁止|别|不用)/.test(transfer[0]);
  const handoff = trimmed.match(
    /(?:然后|接着|随后|最后|再|[。，；])\s*(?:切换到|切换至|打开|启动)\s*(访达|Finder|计算器|Calculator|文本编辑|TextEdit)[。.!！\s]*$/i,
  );
  const activate =
    handoff &&
    !/(?:不要|禁止|不用|无需|别)\s*$/.test(trimmed.slice(0, handoff.index))
      ? /finder|访达/i.test(handoff[1])
        ? "访达"
        : /calculator|计算器/i.test(handoff[1])
          ? "计算器"
          : "文本编辑"
      : "";
  const query = draft
    ? transfer![1].trim()
    : activate
      ? trimmed.slice(0, handoff!.index).trim()
      : trimmed;
  const launcher = LAUNCHER_RE.test(trimmed);
  const music = MUSIC_RE.test(trimmed);
  const isWebQuery = WEB_QUERY_RE.test(trimmed);
  const isPureReadOnlyWebQuery =
    isWebQuery &&
    !draft &&
    !activate &&
    !launcher &&
    !music &&
    !isHighRiskInstruction(trimmed);
  return {
    trimmed,
    draft,
    activate,
    query,
    launcher,
    music,
    isWebQuery,
    isPureReadOnlyWebQuery,
  };
}
function isHighRiskInstruction(raw: string): boolean {
  const lower = raw.toLowerCase();
  const compact = lower.replace(/\s+/g, "");
  return (
    compact.includes("cmd+q") ||
    compact.includes("cmd+w") ||
    compact.includes("command+q") ||
    compact.includes("command+w") ||
    compact.includes("⌘q") ||
    compact.includes("⌘w") ||
    lower.includes("axclosebutton") ||
    /退出应用|强退|关闭窗口|quit app|close window|force quit/i.test(raw) ||
    /永久删除|删除|清空废纸篓|格式化|delete|rm -rf|empty trash|format disk/i.test(raw) ||
    /支付|付款|转账|结账|下单购买|payment|checkout|wire transfer|purchase/i.test(raw) ||
    /提权|管理员权限|修改权限|钥匙串密码|sudo|chmod|chown|privilege|keychain/i.test(raw)
  );
}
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
    [anchor, setAnchor] = useState(
      Number(localStorage.getItem("anchor") ?? "0"),
    ),
    [compact, setCompact] = useState(true),
    [settingsTab, setSettingsTab] = useState<SettingsTab>("basic"),
    [replayIndex, setReplayIndex] = useState<number | null>(null),
    [showWalkthrough, setShowWalkthrough] = useState(
      localStorage.getItem("walkthrough") !== "off",
    ),
    [hideFromCapture, setHideFromCapture] = useState(
      localStorage.getItem("hideFromCapture") === "on",
    );
  const root = useRef<HTMLDivElement>(null),
    field = useRef<HTMLInputElement>(null),
    input = useRef<HTMLTextAreaElement>(null),
    seen = useRef(-1),
    seenRecovery = useRef(""),
    autoSubmittedVoiceRev = useRef(-1),
    confirmShownAt = useRef(0);
  const [confirmArmed, setConfirmArmed] = useState(false);
  const [baseInput, setBaseInput] = useState("");
  const [webAllowed,setWebAllowed]=useState(localStorage.getItem("webAllowed")==="on");
  const [routes,setRoutes]=useState(()=>{
    const saved={...defaults};
    for(const role of roles) saved[role]=localStorage.getItem("model."+role)||defaults[role];
    return saved;
  });
  const editRoute=(role:typeof roles[number],value:string)=>{
    const prevValue = routes[role];
    setRoutes(prev=>({...prev,[role]:value}));
    if(validModel(value)){
      localStorage.setItem("model."+role,value);
      if (value !== prevValue) {
        const wasAllowed = webAllowed;
        setWebAllowed(false);
        localStorage.setItem("webAllowed", "off");
        if (wasAllowed) {
          setNotice("已切换模型，自动执行授权已重置。");
        }
      }
    }
  };
  useEffect(() => {
    void send("privacy_capture", { hide: hideFromCapture }).catch(() => {});
  }, [hideFromCapture]);
  useEffect(() => {
    if (info?.base) setBaseInput(info.base);
  }, [info?.base]);
  useEffect(() => {
    if (page === "consent" || page === "web" || page === "recover") {
      confirmShownAt.current = performance.now();
      setConfirmArmed(false);
      const timer = window.setTimeout(() => setConfirmArmed(true), HIGH_RISK_ARM_MS);
      return () => window.clearTimeout(timer);
    }
    setConfirmArmed(false);
  }, [page]);
  // Only an explicit destination in the user's instruction can request a draft.
  const { draft, activate, query, launcher, music, isWebQuery } =
    analyzeInstruction(text);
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
  const isWriting =
    s.writing === true || (active && execute && (phase === "act" || draft));
  const trace = s.trace ?? [];
  const hasReplay = trace.length > 0 || !!s.timing;
  const activeFrame =
    replayIndex !== null && trace.length > 0
      ? Math.min(replayIndex, trace.length - 1)
      : null;
  const lastInstruction = useRef("");
  const mood = useKiki(phase, page, !!text, keyWindow, notice);
  const width = folded
    ? 96
    : !pill
      ? 432
      : (text && !listening) || isWriting
        ? 430
        : 340;
  const caption =
    notice ||
    (working || listening || phase === "idle" || (phase === "done" && !s.route)
      ? ""
      : s.note);
  const hint =
    phase === "listen"
      ? ""
      : phase === "starting"
        ? "正在启动语音…"
        : phase === "asr"
          ? "正在转写…"
          : paused
            ? "已暂停 · 点继续或输入新指令"
            : caption
              ? execute
                ? "Talk or type"
                : "Show me"
              : working || ["error", "done", "ask"].includes(mood)
                ? notice || s.note
                : execute
                  ? "Talk or type"
                  : "Show me";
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
    if (p === "replay") setReplayIndex(null);
  };
  useEffect(() => {
    void refresh();
    let disposed = false,
      timer = 0;
    const poll = async () => {
      try {
        const next = await send<Session>("state");
        const recKey = next.recovery
          ? `${next.recovery.instruction}\n${next.recovery.address}\n${next.recovery.draft}\n${next.recovery.activate}`
          : "";
        if (!disposed && (next.revision > seen.current || recKey !== seenRecovery.current)) {
          seen.current = next.revision;
          seenRecovery.current = recKey;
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
        height: folded ? 80 : showSlow ? 94 : 60,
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
  const isHighRiskConfirm =
    (page === "consent" && execute) ||
    (page === "web" && (draft || isHighRiskInstruction(text))) ||
    (page === "recover" &&
      !!(s.recovery && (s.recovery.draft || isHighRiskInstruction(s.recovery.instruction))));
  const blockConfirmKey = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (isHighRiskConfirm && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      e.stopPropagation();
    }
  };
  const readPointerConfirm = (
    e: React.MouseEvent<HTMLButtonElement>,
  ): HighRiskConfirm | null => {
    if (e.detail === 0) return null;
    const armedMs = Math.floor(performance.now() - confirmShownAt.current);
    if (armedMs < HIGH_RISK_ARM_MS) return null;
    return {
      highRiskConfirmed: true,
      confirmationMethod: "pointer",
      armedMs,
      fromVoice: false,
    };
  };
  const applyBaseUrl = async () => {
    setNotice("");
    try {
      const res = await send<{ base: string; changed: boolean; keyCleared: boolean }>(
        "set_base_url",
        { base: baseInput.trim() },
      );
      setBaseInput(res.base);
      setModels(undefined);
      await refresh();
      if (res.changed) {
        setWebAllowed(false);
        localStorage.setItem("webAllowed", "off");
        setNotice("已切换网关地址并清除旧密钥，请重新配置新网关密钥。");
      }
    } catch (e) {
      fail(e);
    }
  };
  const startWeb = async (confirm?: HighRiskConfirm) => {
    if (
      await call("web", {
        instruction: query,
        execute,
        consent: true,
        models: routes,
        backup,
        draft,
        activate,
        ...(confirm ?? {}),
      })
    ) {
      setText("");
      go("home");
      (field.current ?? input.current)?.blur();
    }
  };
  useEffect(() => {
    if (page !== "home") return;
    if (s.phase !== "draft" || !s.voice.trim()) return;
    if (autoSubmittedVoiceRev.current === s.revision) return;
    if (!execute || !webAllowed || target) return;
    const parsed = analyzeInstruction(s.voice);
    if (!parsed.isPureReadOnlyWebQuery) return;
    autoSubmittedVoiceRev.current = s.revision;
    lastInstruction.current = parsed.trimmed;
    void (async () => {
      if (
        await call("web", {
          instruction: parsed.query,
          execute: true,
          consent: true,
          models: routes,
          backup,
          draft: false,
          activate: "",
        })
      ) {
        setText("");
        go("home");
        (field.current ?? input.current)?.blur();
      }
    })();
  }, [page, s.phase, s.revision, s.voice, execute, webAllowed, target, routes, backup]);
  const request = async () => {
    if (phase === "launch" || phase === "music" || busy || listening) return;
    lastInstruction.current = text.trim();
    if (!target && execute && !music && isWebQuery) {
      if (webAllowed && !draft && !activate && !isHighRiskInstruction(text)) await startWeb();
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
  const start = async (confirm?: HighRiskConfirm) => {
    if (!target) return;
    go("home");
    input.current?.blur();
    if (
      await call("start", {
        token: target.token,
        instruction: text.trim(),
        execute,
        backup,
        models:routes,
        speed,
        ...(confirm ?? {}),
      })
    ) {
      setCompact(true);
      setText("");
    }
  };
  const voice = async () => {
    if (page === "consent" || page === "web" || page === "recover") return;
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
      if (
        (page === "consent" || page === "web" || page === "recover") &&
        e.metaKey &&
        e.key.toLowerCase() === "d"
      ) {
        e.preventDefault();
        return;
      }
      if (isHighRiskConfirm && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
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
    settings: "偏好控制中心",
    windows: "选择一个窗口",
    consent: execute ? "确认本次操作" : "确认发送窗口画面",
    audio: "网关语音转写",
    web: draft || activate ? "网页查询与跨应用操作" : "浏览器只读查询",
    recover: "确认恢复上次网页任务",
    replay: "脱敏轨迹与证据回放",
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
  const shellClass = pill
    ? "launcher"
    : page === "settings"
      ? "shell shell-ceramic"
      : "shell";
  return (
    <div className={shellClass} ref={root}>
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
            className={[
              "pill",
              "bar",
              "ag-pill",
              keyWindow ? "key" : "",
              isWriting ? "capsule-writing" : "",
            ]
              .filter(Boolean)
              .join(" ")}
            onContextMenu={(e) => {
              e.preventDefault();
              setCompact(false);
            }}
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) drag(e);
            }}
          >
            <Kiki mood={mood} />
            {isWriting && (
              <span className="writing-badge" role="status" aria-label="桌面写入中">
                <AlertTriangle />
                桌面写入中
              </span>
            )}
            {working && (
              <LoaderCircle className="spin progress" aria-label="正在执行" />
            )}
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
                  if (!active && ["done", "error", "ask"].includes(phase))
                    void call("stop");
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
              <IconButton
                label="恢复上次指令，确认后重试"
                click={() => {
                  setText(lastInstruction.current);
                  void call("stop");
                  field.current?.focus();
                }}
              >
                <RefreshCw />
              </IconButton>
            )}
            {!active && hasReplay && (
              <IconButton
                label="查看脱敏轨迹与证据回放"
                click={() => go("replay")}
              >
                <History />
              </IconButton>
            )}
            {!active && s.recovery && (
              <IconButton
                label="恢复上次中断任务"
                click={() => go("recover")}
              >
                <Play />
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
                klass={listening ? "ag-mic-live" : ""}
                click={() => void voice()}
              >
                {phase === "starting" ? (
                  <LoaderCircle className="spin" />
                ) : muted ? (
                  <MicOff />
                ) : (
                  <Mic />
                )}
              </IconButton>
            )}
            {busy && (
              <IconButton label="暂停任务" click={() => void call("pause")}>
                <Pause />
              </IconButton>
            )}
            {(active && phase !== "starting") || muted ? (
              <IconButton
                label="Stop KiteDive"
                klass="halt"
                click={() => void stop()}
              >
                <Square fill="currentColor" />
              </IconButton>
            ) : (
              text.trim() && (
                <IconButton
                  label="提交任务"
                  klass="send send-ready"
                  click={() => void request()}
                >
                  <ArrowRight />
                </IconButton>
              )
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
                {isWriting && (
                  <span className="writing-badge" role="status">
                    <AlertTriangle />
                    桌面写入中
                  </span>
                )}
                {info?.shortcut && !isWriting && <kbd>{info.shortcut}</kbd>}
                <div className="space" />
                {!active && hasReplay && (
                  <IconButton
                    label="脱敏轨迹与证据回放"
                    click={() => go("replay")}
                  >
                    <History />
                  </IconButton>
                )}
                {!active && (
                  <IconButton label="偏好控制中心" click={() => go("settings")}>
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
                      paused
                        ? "输入新指令，或点击上方「继续」恢复"
                        : execute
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
                  <button
                    type="button"
                    className="ag-model-btn"
                    title={`主模型：${routes.primary}（点击切换）`}
                    onClick={() => {
                      setSettingsTab("advanced");
                      go("settings");
                    }}
                  >
                    <SparkleMark />
                    <span className="ag-model-main">
                      {formatModelLabel(routes.primary).main}
                    </span>
                    {formatModelLabel(routes.primary).sub && (
                      <span className="ag-model-sub">
                        {formatModelLabel(routes.primary).sub}
                      </span>
                    )}
                    <ChevronDown className="ag-chevron" />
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
                      klass={text.trim() ? "send send-ready" : "send send-idle"}
                      click={() => void request()}
                    >
                      <ArrowRight />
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
              {!active && !text.trim() && (
                <div className="walkthrough">
                  <div className="walkthrough-head">
                    <span>新手演练</span>
                    <button
                      type="button"
                      className="walkthrough-toggle"
                      onClick={() => {
                        const next = !showWalkthrough;
                        setShowWalkthrough(next);
                        localStorage.setItem(
                          "walkthrough",
                          next ? "on" : "off",
                        );
                      }}
                    >
                      {showWalkthrough ? "收起" : "展开"}
                      {showWalkthrough ? <ChevronUp /> : <ChevronDown />}
                    </button>
                  </div>
                  {showWalkthrough && (
                    <div className="walkthrough-list">
                      <button
                        type="button"
                        className="walkthrough-item"
                        onClick={() => {
                          setTarget(undefined);
                          setExecute(true);
                          setNotice("");
                          if (phase !== "idle") void call("stop");
                          setText("打开计算器");
                          window.setTimeout(() => input.current?.focus(), 0);
                        }}
                      >
                        <span className="walkthrough-icon wt-blue">
                          <Rocket />
                        </span>
                        <span className="walkthrough-body">
                          <strong className="walkthrough-title">应用启动</strong>
                          <span className="walkthrough-desc">
                            填入「打开计算器」，无 Key 即可离线运行
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <span className="walkthrough-tag">免 Key</span>
                          <ChevronRight className="walkthrough-chevron" />
                        </span>
                      </button>
                      <div
                        role="button"
                        tabIndex={0}
                        className="walkthrough-item"
                        onClick={() => {
                          setMuted(false);
                          setNotice("");
                          lastInstruction.current = "";
                          setCompact(true);
                          void call("voice", { cloud: false, execute, rank });
                        }}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            setMuted(false);
                            setNotice("");
                            lastInstruction.current = "";
                            setCompact(true);
                            void call("voice", { cloud: false, execute, rank });
                          }
                        }}
                      >
                        <span className="walkthrough-icon wt-teal">
                          <Mic />
                        </span>
                        <span className="walkthrough-body">
                          <strong className="walkthrough-title">离线语音</strong>
                          <span className="walkthrough-desc">
                            直接开始本机聆听，免网关识别
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <button
                            type="button"
                            className="walkthrough-subbtn"
                            title="使用本地 WAV 音频测试语音指令"
                            onClick={(e) => {
                              e.stopPropagation();
                              setNotice("");
                              lastInstruction.current = "";
                              void call("voice", { file: true, execute, rank });
                            }}
                          >
                            <FileText />
                            WAV
                          </button>
                          <span className="walkthrough-tag">本机</span>
                          <ChevronRight className="walkthrough-chevron" />
                        </span>
                      </div>
                      <button
                        type="button"
                        className="walkthrough-item"
                        onClick={() => {
                          setTarget(undefined);
                          setExecute(true);
                          setNotice("");
                          if (phase !== "idle") void call("stop");
                          setText("查看 Rust 官网最新稳定版本号");
                          window.setTimeout(() => input.current?.focus(), 0);
                        }}
                      >
                        <span className="walkthrough-icon wt-indigo">
                          <Globe />
                        </span>
                        <span className="walkthrough-body">
                          <strong className="walkthrough-title">
                            公开网页核验
                          </strong>
                          <span className="walkthrough-desc">
                            查询 Rust 官网最新稳定版并回放证据
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <span className="walkthrough-tag">公开页</span>
                          <ChevronRight className="walkthrough-chevron" />
                        </span>
                      </button>
                    </div>
                  )}
                </div>
              )}
              {!active && s.recovery && (
                <div className="status paused">
                  <span>检测到上次中断的网页任务，确认原范围后可继续。</span>
                  <button className="continue" onClick={() => go("recover")}>
                    <Play />
                    继续
                  </button>
                  <button
                    className="link"
                    onClick={() => void call("discard_recovery")}
                  >
                    忽略
                  </button>
                </div>
              )}
              {s.note &&
                !notice &&
                !(!active && s.recovery && /中断|恢复|检查点|暂停/.test(s.note)) && (
                <div role="status" className={"status " + phase}>
                  {busy && <LoaderCircle className="spin" />}
                  <span>{listening && s.voice ? s.voice : s.note}</span>
                  {s.step > 0 && <small>第 {s.step} 步</small>}
                  {hasReplay && (
                    <button
                      type="button"
                      className="replay-trigger"
                      onClick={() => go("replay")}
                    >
                      <History />
                      轨迹回放
                    </button>
                  )}
                </div>
              )}
              {!(
                s.note &&
                !notice &&
                !(!active && s.recovery && /中断|恢复|检查点|暂停/.test(s.note))
              ) &&
                hasReplay && (
                <div role="status" className="status replay-strip">
                  <span>
                    {trace.length > 0
                      ? `已记录 ${trace.length} 条脱敏轨迹`
                      : "已记录本次任务耗时"}
                  </span>
                  <button
                    type="button"
                    className="replay-trigger"
                    onClick={() => go("replay")}
                  >
                    <History />
                    查看轨迹回放
                  </button>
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
            <section className="control-center">
              <div className="cc-topbar">
                <div className="cc-segmented" role="tablist" aria-label="偏好分类">
                  <button
                    type="button"
                    role="tab"
                    aria-selected={settingsTab === "basic"}
                    className={
                      settingsTab === "basic" ? "cc-tab active" : "cc-tab"
                    }
                    onClick={() => setSettingsTab("basic")}
                  >
                    <SlidersHorizontal />
                    <span>基础场景</span>
                  </button>
                  <button
                    type="button"
                    role="tab"
                    aria-selected={settingsTab === "advanced"}
                    className={
                      settingsTab === "advanced" ? "cc-tab active" : "cc-tab"
                    }
                    onClick={() => setSettingsTab("advanced")}
                  >
                    <Cpu />
                    <span>进阶分工</span>
                  </button>
                </div>
                {hasReplay && (
                  <button
                    type="button"
                    className="cc-replay-pill"
                    onClick={() => go("replay")}
                  >
                    <History />
                    <span>脱敏轨迹</span>
                  </button>
                )}
              </div>
              <div className="cc-pane" role="tabpanel">
                {settingsTab === "basic" ? (
                  <>
                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>系统权限与安全态</h4>
                        <button
                          type="button"
                          className="cc-recheck"
                          onClick={() => void refresh()}
                        >
                          <RefreshCw />
                          立即复检
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">屏幕录制</span>
                        <span
                          className={
                            info?.screen ? "cc-badge ok" : "cc-badge warn"
                          }
                        >
                          {info?.screen ? "已允许" : "未授权"}
                        </span>
                        <button
                          type="button"
                          className="cc-action"
                          onClick={() =>
                            info?.screen
                              ? void refresh()
                              : void call("access", { kind: "screen" }).then(
                                  refresh,
                                )
                          }
                        >
                          {info?.screen ? "复检" : "前往授权"}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">辅助功能</span>
                        <span
                          className={info?.ax ? "cc-badge ok" : "cc-badge warn"}
                        >
                          {info?.ax ? "已允许" : "未授权"}
                        </span>
                        <button
                          type="button"
                          className="cc-action"
                          onClick={() =>
                            info?.ax
                              ? void refresh()
                              : void call("access", { kind: "ax" }).then(
                                  refresh,
                                )
                          }
                        >
                          {info?.ax ? "复检" : "前往授权"}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">麦克风</span>
                        <span
                          className={
                            info?.mic ? "cc-badge ok" : "cc-badge warn"
                          }
                        >
                          {info?.mic ? "已允许" : "未授权"}
                        </span>
                        <button
                          type="button"
                          className="cc-action"
                          onClick={() =>
                            info?.mic
                              ? void refresh()
                              : void call("access", { kind: "mic" }).then(
                                  refresh,
                                )
                          }
                        >
                          {info?.mic ? "复检" : "前往授权"}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">安全输入态</span>
                        <span
                          className={
                            info?.secureInput
                              ? "cc-badge amber"
                              : "cc-badge ok"
                          }
                        >
                          {info?.secureInput ? "已开启 · 暂停写入" : "正常"}
                        </span>
                        <button
                          type="button"
                          className="cc-action"
                          onClick={() => void refresh()}
                        >
                          复检
                        </button>
                      </div>
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>交互与停靠</h4>
                      </div>
                      <button
                        type="button"
                        className="row"
                        onClick={() => void call("shortcut").then(refresh)}
                      >
                        <span>唤起快捷键</span>
                        <span className="cc-inline-val">
                          {info?.shortcut || "未设置"} <RefreshCw />
                        </span>
                      </button>
                      <div className="row">
                        <span>动作节奏</span>
                        <div className="modes">
                          {[1200, 700, 300].map((x, i) => (
                            <button
                              type="button"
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
                        <span>停靠位置</span>
                        <div className="modes">
                          {[-1, 0, 1].map((x) => (
                            <button
                              type="button"
                              key={x}
                              className={anchor === x ? "selected" : ""}
                              onClick={() => {
                                setAnchor(x);
                                localStorage.setItem("anchor", String(x));
                                void call("layout", {
                                  height: root.current?.offsetHeight,
                                  anchor: x,
                                });
                              }}
                            >
                              {["靠左", "居中", "靠右"][x + 1]}
                            </button>
                          ))}
                        </div>
                      </div>
                      <button
                        type="button"
                        className="row"
                        role="switch"
                        aria-checked={hideFromCapture}
                        title="开启可防截屏泄露，关闭方便测试截图"
                        onClick={() => {
                          const next = !hideFromCapture;
                          setHideFromCapture(next);
                          localStorage.setItem(
                            "hideFromCapture",
                            next ? "on" : "off",
                          );
                        }}
                      >
                        <span className="cc-row-copy">
                          <span>系统截屏自动隐藏浮窗</span>
                          <small className="cc-row-sub">
                            开启可防截屏泄露，关闭方便测试截图
                          </small>
                        </span>
                        <i
                          className={
                            hideFromCapture ? "switch yes" : "switch"
                          }
                        />
                      </button>
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>本机离线语音</h4>
                      </div>
                      <p className="cc-note">
                        默认本机识别，无需网关与 API Key。执行模式下本机应用启动与
                        QQ 音乐点歌（以及已开启自动授权的公开网页只读查询）可全语音直达执行；高危与桌面写入操作仍需鼠标指针手动确认。
                      </p>
                      <button
                        type="button"
                        className="row"
                        onClick={() => {
                          go("home");
                          lastInstruction.current = "";
                          void call("voice", { file: true, execute, rank });
                        }}
                      >
                        <span>本机识别 WAV 语音指令…</span>
                        <FileText />
                      </button>
                    </div>

                    {s.timing && (
                      <div className="cc-card">
                        <div className="cc-card-head">
                          <h4>本次任务 · 启动后累计耗时</h4>
                        </div>
                        <p className="cc-note">{s.timing}</p>
                      </div>
                    )}
                  </>
                ) : (
                  <>
                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>模型网关与密钥</h4>
                      </div>
                      <div className="base-row cc-base-row">
                        <input
                          className="base-input"
                          aria-label="网关地址"
                          placeholder="https://... 或 http://127.0.0.1:3425/v1"
                          value={baseInput}
                          onChange={(e) => setBaseInput(e.target.value)}
                        />
                        <button
                          className="base-apply"
                          type="button"
                          onClick={() => void applyBaseUrl()}
                        >
                          应用地址
                        </button>
                      </div>
                      <button
                        type="button"
                        className="row"
                        onClick={() => void key()}
                      >
                        <span>
                          <KeyRound />
                          {info?.env ? "使用环境密钥" : "设置钥匙串密钥"}
                        </span>
                        <ChevronRight />
                      </button>
                      <button
                        type="button"
                        className="row"
                        onClick={() => void detect()}
                      >
                        <span className="address">{info?.base}</span>
                        <span className="link">
                          {loading ? "检测中" : "检查模型"}
                          <RefreshCw className={loading ? "spin" : ""} />
                        </span>
                      </button>
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>模型角色分工</h4>
                      </div>
                      <datalist id="model-ids">
                        {[
                          ...new Set([
                            ...Object.values(defaults),
                            ...(models?.ids ?? []),
                          ]),
                        ].map((id) => (
                          <option key={id} value={id} />
                        ))}
                      </datalist>
                      {roles.map((role, i) => (
                        <label key={role} className="row">
                          <span>{["主模型", "网页验收", "备用模型"][i]}</span>
                          <input
                            className="cc-model-input"
                            list="model-ids"
                            value={routes[role]}
                            onChange={(e) => editRoute(role, e.target.value)}
                            onBlur={() => {
                              if (!validModel(routes[role]))
                                editRoute(
                                  role,
                                  localStorage.getItem("model." + role) ||
                                    defaults[role],
                                );
                            }}
                          />
                          {models && (
                            <span className="cc-model-check">
                              {models.ids.includes(routes[role]) ? "✓" : "未列出"}
                            </span>
                          )}
                        </label>
                      ))}
                      <button
                        type="button"
                        className="row"
                        onClick={() =>
                          roles.forEach((role) => editRoute(role, defaults[role]))
                        }
                      >
                        <span>恢复默认模型</span>
                        <RefreshCw />
                      </button>
                      {setting(
                        "backup",
                        backup,
                        setBackup,
                        "临时故障时允许备用模型",
                      )}
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>网关能力开关</h4>
                      </div>
                      {setting(
                        "voice",
                        cloud,
                        setCloud,
                        "网关转写 · GPT-6.3 Astra",
                      )}
                      {setting(
                        "rank",
                        rank,
                        setRank,
                        "网关判断原唱 · 发送歌名和候选歌手",
                      )}
                      {setting(
                        "webAllowed",
                        webAllowed,
                        setWebAllowed,
                        "允许网页查询自动发送至网关",
                      )}
                    </div>
                  </>
                )}
              </div>
            </section>
          )}
          {page === "replay" && (
            <section className="replay-page">
              <div className="replay-banner">
                <ShieldCheck />
                <span>仅保存脱敏轨迹 · 零录屏存储</span>
              </div>
              {s.timing && <div className="replay-timing">{s.timing}</div>}
              {trace.length > 0 ? (
                <>
                  <div className="replay-stepper">
                    <button
                      type="button"
                      className="replay-step-btn"
                      disabled={activeFrame === 0}
                      onClick={() =>
                        setReplayIndex(
                          activeFrame === null
                            ? Math.max(0, trace.length - 1)
                            : Math.max(0, activeFrame - 1),
                        )
                      }
                    >
                      <ChevronLeft />
                      上一帧
                    </button>
                    <span className="replay-counter">
                      {activeFrame === null
                        ? `全部 ${trace.length} 帧`
                        : `第 ${activeFrame + 1} / ${trace.length} 帧`}
                    </span>
                    <button
                      type="button"
                      className="replay-step-btn"
                      disabled={activeFrame === trace.length - 1}
                      onClick={() =>
                        setReplayIndex(
                          activeFrame === null
                            ? 0
                            : Math.min(trace.length - 1, activeFrame + 1),
                        )
                      }
                    >
                      下一帧
                      <ChevronRight />
                    </button>
                    <button
                      type="button"
                      className={
                        activeFrame === null
                          ? "replay-step-btn active"
                          : "replay-step-btn"
                      }
                      onClick={() =>
                        setReplayIndex(activeFrame === null ? 0 : null)
                      }
                    >
                      {activeFrame === null ? "单帧步进" : "全部展开"}
                    </button>
                  </div>
                  {activeFrame !== null && (
                    <div className="replay-dots" role="tablist" aria-label="帧索引">
                      {trace.map((entry, idx) => (
                        <button
                          key={`${entry.atMs}-${idx}`}
                          type="button"
                          className={
                            idx === activeFrame ? "replay-dot active" : "replay-dot"
                          }
                          onClick={() => setReplayIndex(idx)}
                          title={`第 ${idx + 1} 帧 · ${entry.stage}`}
                        >
                          {idx + 1}
                        </button>
                      ))}
                    </div>
                  )}
                  <ol className="timeline">
                    {(activeFrame === null
                      ? trace.map((entry, idx) => ({ entry, idx }))
                      : [{ entry: trace[activeFrame], idx: activeFrame }]
                    ).map(({ entry, idx }) => (
                      <li
                        key={`${entry.atMs}-${idx}`}
                        className={
                          activeFrame === idx
                            ? "trace-item focused"
                            : "trace-item"
                        }
                        onClick={() => {
                          if (activeFrame === null) setReplayIndex(idx);
                        }}
                      >
                        <div className="trace-rail">
                          <span className="trace-dot" />
                          <span className="trace-line" />
                        </div>
                        <div className="trace-card">
                          <div className="trace-head">
                            <span className="trace-time">+{entry.atMs}ms</span>
                            <span className="trace-stage">{entry.stage}</span>
                            {entry.phase && entry.phase !== entry.stage && (
                              <span className="trace-phase">{entry.phase}</span>
                            )}
                          </div>
                          <div className="trace-note">{entry.note}</div>
                          {entry.url && (
                            <div className="trace-url">
                              <Link2 />
                              <span>{entry.url}</span>
                            </div>
                          )}
                          {entry.reason && (
                            <div className="trace-reason">
                              <AlertTriangle />
                              <span>{entry.reason}</span>
                            </div>
                          )}
                          {entry.quote && (
                            <blockquote className="trace-quote">
                              {entry.quote}
                            </blockquote>
                          )}
                        </div>
                      </li>
                    ))}
                  </ol>
                </>
              ) : (
                <p className="replay-empty">
                  暂无可回放的任务轨迹。执行一次任务后即可在此按帧核验脱敏轨迹与证据原文。
                </p>
              )}
            </section>
          )}
          {page === "recover" && (
            <section className={isHighRiskConfirm ? "high-risk-panel" : undefined}>
              {s.recovery ? (
                <>
                  {isHighRiskConfirm && (
                    <div className="high-risk-badge">
                      <AlertTriangle />
                      <span>高危操作确认 · 仅限鼠标指针点击（禁止键盘与语音确认）</span>
                    </div>
                  )}
                  <blockquote>{s.recovery.instruction}</blockquote>
                  <p>已记录的页面：{s.recovery.address}</p>
                  <p>
                    {s.recovery.draft
                      ? "原动作范围：核验后在文本编辑中新建文稿，仅写入证据原文和网址，回读核对，不保存或发送。"
                      : "原动作范围：仅公开网页只读查询，不允许升级为桌面写入。"}
                  </p>
                  {s.recovery.activate && (
                    <p>原切换目标：最后切换到{s.recovery.activate}并核对前台应用。</p>
                  )}
                  <p className="scope">
                    <ShieldCheck />
                    继续前会重新核对当前浏览器页面与非编辑态，不会从头重跑已完成入口，不会重放已派发写入。
                  </p>
                  <button
                    className={isHighRiskConfirm ? "primary high-risk-btn" : "primary"}
                    disabled={isHighRiskConfirm && !confirmArmed}
                    onKeyDown={blockConfirmKey}
                    onClick={async (e) => {
                      const rec = s.recovery;
                      if (!rec) return;
                      let confirm: HighRiskConfirm | undefined;
                      if (isHighRiskConfirm) {
                        const c = readPointerConfirm(e);
                        if (!c) return;
                        confirm = c;
                      }
                      const ok = await call("resume", {
                        disk: true,
                        consent: true,
                        instruction: rec.instruction,
                        draft: rec.draft,
                        activate: rec.activate,
                        backup: rec.backup,
                        models: rec.models,
                        ...(confirm ?? {}),
                      });
                      if (ok) {
                        setPage("home");
                        setCompact(true);
                      }
                    }}
                  >
                    {isHighRiskConfirm && !confirmArmed ? "防误触倒计时中…" : "确认原范围并继续"}
                    <CornerDownLeft />
                  </button>
                  <button
                    className="row"
                    onClick={async () => {
                      await call("discard_recovery");
                      go("home");
                    }}
                  >
                    放弃恢复
                  </button>
                </>
              ) : (
                <p>检查点已失效、已派发或不存在，无法恢复。</p>
              )}
            </section>
          )}
          {page === "web" && (
            <section className={isHighRiskConfirm ? "high-risk-panel" : undefined}>
              {isHighRiskConfirm && (
                <div className="high-risk-badge">
                  <AlertTriangle />
                  <span>高危操作确认 · 仅限鼠标指针点击（禁止键盘与语音确认）</span>
                </div>
              )}
              <blockquote>{text}</blockquote>
              <p>在本机跨窗口匹配目标标签。指令、任务路径、目标页标题、链接和部分正文会发到 {info?.base} 用于规划和验收。网关可能转发给模型。仅用于公开网页。</p>
              <p>主模型 {routes.primary} · 验收 {routes.verifier}{backup?" · 备用 "+routes.fallback:""}</p>
              {draft && <p>核验后在文本编辑中新建文稿，仅写入证据原文和网址，回读核对，不保存或发送。</p>}
              {activate && <p>最后切换到{activate}并核对前台应用。</p>}
              <p className="scope"><ShieldCheck />双击 Esc 或点击停止可接管。五分钟内重试同一指令可从原页面继续。</p>
              <div className="group">{setting("webAllowed",webAllowed,setWebAllowed,"以后自动执行网页查询")}</div>
              <button
                className={isHighRiskConfirm ? "primary high-risk-btn" : "primary"}
                disabled={isHighRiskConfirm && !confirmArmed}
                onKeyDown={blockConfirmKey}
                onClick={(e) => {
                  if (isHighRiskConfirm) {
                    const c = readPointerConfirm(e);
                    if (!c) return;
                    void startWeb(c);
                  } else {
                    void startWeb();
                  }
                }}
              >
                {isHighRiskConfirm && !confirmArmed
                  ? "防误触倒计时中…"
                  : activate
                    ? "查询并切换应用"
                    : draft
                      ? "查询并新建文稿"
                      : "开始查询"}
                <CornerDownLeft />
              </button>
            </section>
          )}
          {page === "consent" && (
            <section className={isHighRiskConfirm ? "high-risk-panel" : undefined}>
              {isHighRiskConfirm && (
                <div className="high-risk-badge">
                  <AlertTriangle />
                  <span>高危操作确认 · 仅限鼠标指针点击（禁止键盘与语音确认）</span>
                </div>
              )}
              <div className="review">
                <TargetIcon target={target} />
                <strong>{target?.app}</strong>
                <span>{target?.title}</span>
              </div>
              <blockquote>{text}</blockquote>
              <p>
                将向 {info?.base}{" "}
                发送所选窗口的画面、控件名称及指令。网关可能转发给 {routes.primary}
                {backup ? " 或 "+routes.fallback : ""}。请先隐藏敏感内容。
              </p>
              <p className="scope">
                <ShieldCheck />
                {execute
                  ? "本次允许受限操作。移动鼠标暂停。"
                  : "仅允许标注，绝不操作窗口。"}
              </p>
              <button
                className={isHighRiskConfirm ? "primary high-risk-btn" : "primary"}
                disabled={(isHighRiskConfirm && !confirmArmed) || (execute && !supported)}
                onKeyDown={blockConfirmKey}
                onClick={(e) => {
                  if (isHighRiskConfirm) {
                    const c = readPointerConfirm(e);
                    if (!c) return;
                    void start(c);
                  } else {
                    void start();
                  }
                }}
              >
                {isHighRiskConfirm && !confirmArmed
                  ? "防误触倒计时中…"
                  : execute
                    ? "允许本次执行"
                    : "开始指引"}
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
                  ? "本机应用启动、QQ 音乐点歌及已授权的公开网页只读查询将直接执行，高危与桌面写入仍需鼠标手动确认。"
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
