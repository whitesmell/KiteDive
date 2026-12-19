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
import {
  LOCALE_OPTIONS,
  LOCALE_STORAGE_KEY,
  type Locale,
  type MessageKey,
  getInitialLocale,
  setDocumentLang,
  translate,
} from "./i18n";

type Win = { token: string; app: string; title: string; bundle: string };
type ProviderConfig = {
  id: string;
  name: string;
  baseUrl: string;
  timeoutSecs?: number;
  useSystemProxy?: boolean;
};
type RoleBinding = { providerId: string; model: string };
type RoleBindings = {
  primary?: RoleBinding;
  verifier?: RoleBinding;
  fallback?: RoleBinding;
  asr?: RoleBinding;
  rank?: RoleBinding;
};
type Info = {
  screen: boolean;
  ax: boolean;
  mic: boolean;
  secureInput?: boolean;
  hideFromCapture?: boolean;
  base: string;
  env: boolean;
  missingModelKey?: boolean;
  shortcut: string;
  asrModel?: string;
  rankModel?: string;
  timeoutSecs?: number;
  useSystemProxy?: boolean;
  providers?: ProviderConfig[];
  roleBindings?: RoleBindings;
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
  nav?: { seq: number; page: "home" | "settings" } | null;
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
    throw new Error(translate(getInitialLocale(), "common.desktopOnly"));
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
function Wave({ volume, label = "音量" }: { volume: number; label?: string }) {
  return (
    <div className="wave" aria-label={label}>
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
  const [locale, setLocale] = useState<Locale>(() => getInitialLocale());
  const t = (key: MessageKey, vars?: Record<string, string | number>) =>
    translate(locale, key, vars);
  useEffect(() => {
    setDocumentLang(locale);
    void send("menu_locale", { locale }).catch(() => {});
  }, [locale]);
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
    seenNav = useRef(0),
    autoSubmittedVoiceRev = useRef(-1),
    confirmShownAt = useRef(0);
  const [confirmArmed, setConfirmArmed] = useState(false);
  const [baseInput, setBaseInput] = useState("");
  const [asrInput, setAsrInput] = useState("");
  const [rankInput, setRankInput] = useState("");
  const [timeoutInput, setTimeoutInput] = useState(30);
  const [useProxy, setUseProxy] = useState(true);
  const [roleBindings, setRoleBindings] = useState<RoleBindings>({});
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
          setNotice(t("notice.modelSwitched"));
        }
      }
    }
  };
  useEffect(() => {
    void send("privacy_capture", { hide: hideFromCapture }).catch(() => {});
  }, [hideFromCapture]);
  useEffect(() => {
    if (info?.base) setBaseInput(info.base);
    if (info?.asrModel) setAsrInput(info.asrModel);
    if (info?.rankModel) setRankInput(info.rankModel);
    if (typeof info?.timeoutSecs === "number") setTimeoutInput(info.timeoutSecs);
    if (typeof info?.useSystemProxy === "boolean") setUseProxy(info.useSystemProxy);
    if (info?.roleBindings) setRoleBindings(info.roleBindings);
  }, [info?.base, info?.asrModel, info?.rankModel, info?.timeoutSecs, info?.useSystemProxy, info?.roleBindings]);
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
  const [setupDismissed, setSetupDismissed] = useState(false);
  const [keyWindow, setKeyWindow] = useState(() => document.hasFocus());
  useEffect(() => {
    setSlow(false);
    if (!working || phase !== "plan") return;
    const timer = window.setTimeout(() => setSlow(true), 8000);
    return () => clearTimeout(timer);
  }, [working, phase]);
  const showSlow = working && phase === "plan" && slow;
  const missingPermissions = !!info && (!info.screen || !info.ax);
  const missingModel = info?.missingModelKey === true;
  const needsSetup = missingPermissions || missingModel;
  const showSetupPrompt =
    pill && !folded && !active && !showSlow && !setupDismissed && needsSetup;
  const setupLabel =
    missingPermissions && missingModel
      ? t("pill.setupMissingBoth")
      : missingPermissions
        ? t("pill.setupMissingPermissions")
        : t("pill.setupMissingModel");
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
        ? t("pill.startingVoice")
        : phase === "asr"
          ? t("pill.transcribing")
          : paused
            ? t("pill.pausedHint")
            : caption
              ? execute
                ? t("pill.placeholderExecute")
                : t("pill.placeholderGuide")
              : working || ["error", "done", "ask"].includes(mood)
                ? notice || s.note
                : execute
                  ? t("pill.placeholderExecute")
                  : t("pill.placeholderGuide");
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
        if (!disposed && next.nav && next.nav.seq > seenNav.current) {
          seenNav.current = next.nav.seq;
          if (next.nav.page === "settings") {
            go("settings");
          } else {
            setPage("home");
            setCompact(false);
          }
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
        height: folded ? 80 : showSlow || showSetupPrompt ? 94 : 60,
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
  }, [width, pill, working, showSlow, folded, showSetupPrompt]);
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
  const applyBaseUrl = async (overrideUrl?: string) => {
    setNotice("");
    const targetUrl = (overrideUrl ?? baseInput).trim();
    try {
      const res = await send<{ base: string; changed: boolean; keyCleared: boolean; hasKey?: boolean }>(
        "set_base_url",
        { base: targetUrl },
      );
      setBaseInput(res.base);
      setModels(undefined);
      await refresh();
      if (res.changed) {
        setWebAllowed(false);
        localStorage.setItem("webAllowed", "off");
        setNotice(t("notice.baseUrlSwitched"));
      }
    } catch (e) {
      fail(e);
    }
  };
  const saveModelConfig = async (patch: {
    asrModel?: string;
    rankModel?: string;
    timeoutSecs?: number;
    useSystemProxy?: boolean;
  }) => {
    try {
      await send("set_model_config", patch);
      await refresh();
    } catch (e) {
      fail(e);
    }
  };
  const saveRoleBinding = async (role: keyof RoleBindings, providerId: string, model: string) => {
    const next: RoleBindings = { ...roleBindings };
    if (!providerId || !validModel(model)) {
      delete next[role];
    } else {
      next[role] = { providerId, model };
    }
    setWebAllowed(false);
    localStorage.setItem("webAllowed", "off");
    setRoleBindings(next);
    try {
      await send("set_role_bindings", next);
      await refresh();
    } catch (e) {
      setRoleBindings(info?.roleBindings ?? {});
      fail(e);
    }
  };
  const destinations = (web: boolean) => {
    const bases = roles
      .filter(role => (web || role !== "verifier") && (backup || role !== "fallback"))
      .map(role => info?.providers?.find(p => p.id === roleBindings[role]?.providerId)?.baseUrl ?? info?.base);
    return [...new Set(bases)].filter(Boolean).join(", ");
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
        setNotice(t("notice.guideCannotLaunch"));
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
      setNotice(t("notice.permissionsRequired"));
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
    <IconButton label={t("common.back")} click={() => go("home")}>
      <ChevronLeft />
    </IconButton>
  );
  const title = {
    settings: t("title.settings"),
    windows: t("title.windows"),
    consent: execute ? t("title.consentExecute") : t("title.consentGuide"),
    audio: t("title.audio"),
    web: draft || activate ? t("title.webCrossApp") : t("title.webReadOnly"),
    recover: t("title.recover"),
    replay: t("title.replay"),
    home: t("title.home"),
  }[page];
  const controls = (
    <>
      {busy && (
        <IconButton label={t("common.pause")} click={() => void call("pause")}>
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
          {t("common.continue")}
        </button>
      )}
      {active && (
        <IconButton
          label={phase === "marked" ? t("common.clearMark") : t("common.stop")}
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
          {t("common.allow")}
        </span>
      ) : (
        <span className="link">
          {t("common.authorize")}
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
            aria-label={t("pill.expandVoice")}
            onClick={() => setFold(false)}
          >
            <Kiki mood="listen" locale={locale} />
          </button>
          <div className="pill bar">
            {t("pill.listening")}
            <IconButton
              label={t("pill.stopKiteDive")}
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
            <button
              type="button"
              className="kiki-trigger"
              title={t("pill.openFullHint")}
              aria-label={t("pill.openFullHint")}
              onDoubleClick={(e) => {
                e.stopPropagation();
                setCompact(false);
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                setCompact(false);
              }}
            >
              <Kiki mood={mood} locale={locale} />
              {needsSetup && <span className="kiki-dot" aria-hidden="true" />}
            </button>
            {isWriting && (
              <span className="writing-badge" role="status" aria-label={t("pill.writing")}>
                <AlertTriangle />
                {t("pill.writing")}
              </span>
            )}
            {working && (
              <LoaderCircle className="spin progress" aria-label={t("pill.working")} />
            )}
            <div className="entry">
              {phase === "listen" && !text && <Wave volume={s.level} label={t("common.volume")} />}
              <input
                ref={field}
                aria-label={t("pill.instructions")}
                aria-description={t("pill.instructionsHint")}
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
            {mood === "done" && <Check className="success" aria-label={t("kiki.done")} />}
            {phase === "error" && !text && lastInstruction.current && (
              <IconButton
                label={t("pill.retryLast")}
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
                label={t("pill.viewReplay")}
                click={() => go("replay")}
              >
                <History />
              </IconButton>
            )}
            {!active && s.recovery && (
              <IconButton
                label={t("pill.resumeInterrupted")}
                click={() => go("recover")}
              >
                <Play />
              </IconButton>
            )}
            {!working && phase !== "asr" && (
              <IconButton
                label={
                  phase === "starting"
                    ? t("pill.cancelVoice")
                    : listening
                      ? t("pill.muteMic")
                      : muted
                        ? t("pill.unmuteMic")
                        : t("pill.speak")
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
              <IconButton label={t("common.pauseTask")} click={() => void call("pause")}>
                <Pause />
              </IconButton>
            )}
            {(active && phase !== "starting") || muted ? (
              <IconButton
                label={t("pill.stopKiteDive")}
                klass="halt"
                click={() => void stop()}
              >
                <Square fill="currentColor" />
              </IconButton>
            ) : (
              text.trim() && (
                <IconButton
                  label={t("pill.submit")}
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
              aria-label={t("pill.dismissSlowConnection")}
              onClick={() => setSlow(false)}
            >
              <WifiOff /> {t("pill.slowConnection")}
            </button>
          )}
          {showSetupPrompt && (
            <div className="setup-hint" role="status">
              <button
                type="button"
                className="setup-hint-main"
                onClick={() => go("settings")}
              >
                <AlertTriangle />
                <span>{setupLabel}</span>
              </button>
              <button
                type="button"
                className="setup-hint-close"
                aria-label={t("pill.dismissSetup")}
                onClick={() => setSetupDismissed(true)}
              >
                ×
              </button>
            </div>
          )}
        </>
      ) : (
        <>
          <header onMouseDown={drag}>
            {page !== "home" && back}
            <Kiki mood={mood} locale={locale} />
            <strong>{title}</strong>
            {page === "home" && (
              <>
                <IconButton label={t("home.collapse")} click={() => setCompact(true)}>
                  <ChevronDown />
                </IconButton>
                {isWriting && (
                  <span className="writing-badge" role="status">
                    <AlertTriangle />
                    {t("pill.writing")}
                  </span>
                )}
                {info?.shortcut && !isWriting && <kbd>{info.shortcut}</kbd>}
                <div className="space" />
                {!active && hasReplay && (
                  <IconButton
                    label={t("title.replay")}
                    click={() => go("replay")}
                  >
                    <History />
                  </IconButton>
                )}
                {!active && (
                  <IconButton label={t("title.settings")} click={() => go("settings")}>
                    <Settings2 />
                  </IconButton>
                )}
                <IconButton
                  label={t("home.close")}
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
                    <Wave volume={s.level} label={t("common.volume")} />
                    <span>
                      {phase === "asr"
                        ? t("home.transcribingShort")
                        : cloud
                          ? t("home.gatewayRecording")
                          : t("home.localListening")}
                    </span>
                  </div>
                ) : (
                  <textarea
                    autoFocus
                    ref={input}
                    rows={2}
                    maxLength={1000}
                    aria-label={t("pill.instructions")}
                    placeholder={
                      paused
                        ? t("home.textareaPaused")
                        : execute
                          ? t("home.textareaExecute")
                          : t("home.textareaGuide")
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
                        : t("home.selectWindow")}
                    </span>
                    <ChevronDown />
                  </button>
                  <button
                    type="button"
                    className="ag-model-btn"
                    title={t("home.primaryModelTitle", { model: routes.primary })}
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
                      label={listening ? t("home.finishRecording") : t("home.voiceShortcut")}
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
                      label={t("pill.submit")}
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
                      {x ? t("home.modeExecute") : t("home.modeGuide")}
                    </button>
                  ))}
                </div>
                <span className="footnote">
                  {launcher && !target && execute
                    ? t("home.footnoteLaunch")
                    : active
                      ? t("home.footnoteActive")
                      : execute
                        ? t("home.footnoteExecute")
                        : t("home.footnoteGuide")}
                </span>
              </footer>
              {!active && !text.trim() && (
                <div className="walkthrough">
                  <div className="walkthrough-head">
                    <span>{t("wt.heading")}</span>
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
                      {showWalkthrough ? t("wt.collapse") : t("wt.expand")}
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
                          setText(t("wt.launchPrompt"));
                          window.setTimeout(() => input.current?.focus(), 0);
                        }}
                      >
                        <span className="walkthrough-icon wt-blue">
                          <Rocket />
                        </span>
                        <span className="walkthrough-body">
                          <strong className="walkthrough-title">{t("wt.launchTitle")}</strong>
                          <span className="walkthrough-desc">
                            {t("wt.launchDesc")}
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <span className="walkthrough-tag">{t("wt.launchTag")}</span>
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
                          <strong className="walkthrough-title">{t("wt.voiceTitle")}</strong>
                          <span className="walkthrough-desc">
                            {t("wt.voiceDesc")}
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <button
                            type="button"
                            className="walkthrough-subbtn"
                            title={t("wt.voiceWavTitle")}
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
                          <span className="walkthrough-tag">{t("wt.voiceTag")}</span>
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
                          setText(t("wt.webPrompt"));
                          window.setTimeout(() => input.current?.focus(), 0);
                        }}
                      >
                        <span className="walkthrough-icon wt-indigo">
                          <Globe />
                        </span>
                        <span className="walkthrough-body">
                          <strong className="walkthrough-title">
                            {t("wt.webTitle")}
                          </strong>
                          <span className="walkthrough-desc">
                            {t("wt.webDesc")}
                          </span>
                        </span>
                        <span className="walkthrough-meta">
                          <span className="walkthrough-tag">{t("wt.webTag")}</span>
                          <ChevronRight className="walkthrough-chevron" />
                        </span>
                      </button>
                    </div>
                  )}
                </div>
              )}
              {!active && s.recovery && (
                <div className="status paused">
                  <span>{t("home.recoveryDetected")}</span>
                  <button className="continue" onClick={() => go("recover")}>
                    <Play />
                    {t("common.continue")}
                  </button>
                  <button
                    className="link"
                    onClick={() => void call("discard_recovery")}
                  >
                    {t("common.ignore")}
                  </button>
                </div>
              )}
              {s.note &&
                !notice &&
                !(!active && s.recovery && /中断|恢复|检查点|暂停/.test(s.note)) && (
                <div role="status" className={"status " + phase}>
                  {busy && <LoaderCircle className="spin" />}
                  <span>{listening && s.voice ? s.voice : s.note}</span>
                  {s.step > 0 && <small>{t("home.step", { step: s.step })}</small>}
                  {hasReplay && (
                    <button
                      type="button"
                      className="replay-trigger"
                      onClick={() => go("replay")}
                    >
                      <History />
                      {t("home.replayButton")}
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
                      ? t("home.traceRecorded", { count: trace.length })
                      : t("home.timingRecorded")}
                  </span>
                  <button
                    type="button"
                    className="replay-trigger"
                    onClick={() => go("replay")}
                  >
                    <History />
                    {t("home.viewReplayButton")}
                  </button>
                </div>
              )}
              {execute && target && !supported && (
                <div className="notice">
                  {t("home.unsupportedExecute")}
                </div>
              )}
            </>
          )}
          {page === "windows" && (
            <section>
              <p>{t("windows.intro")}</p>
              {!info?.screen && permissions("screen", t("windows.screenRecording"), false)}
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
                      <strong>{t("windows.clearTarget")}</strong>
                      <span>{t("windows.clearTargetSub")}</span>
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
                      <span>{w.title || t("windows.untitled")}</span>
                    </div>
                    {target?.token === w.token ? <Check /> : <ChevronRight />}
                  </button>
                ))}
                {!wins.length && !loading && (
                  <p>{t("windows.empty")}</p>
                )}
              </div>
              <button className="row link" onClick={() => void list()}>
                <span>{t("windows.refresh")}</span>
                <RefreshCw className={loading ? "spin" : ""} />
              </button>
            </section>
          )}
          {page === "settings" && (
            <section className="control-center">
              <div className="cc-topbar">
                <div className="cc-segmented" role="tablist" aria-label={t("cc.tablist")}>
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
                    <span>{t("cc.tabBasic")}</span>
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
                    <span>{t("cc.tabAdvanced")}</span>
                  </button>
                </div>
                {hasReplay && (
                  <button
                    type="button"
                    className="cc-replay-pill"
                    onClick={() => go("replay")}
                  >
                    <History />
                    <span>{t("cc.replayPill")}</span>
                  </button>
                )}
              </div>
              <div className="cc-pane" role="tabpanel">
                {settingsTab === "basic" ? (
                  <>
                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>{t("cc.permsTitle")}</h4>
                        <button
                          type="button"
                          className="cc-recheck"
                          onClick={() => void refresh()}
                        >
                          <RefreshCw />
                          {t("cc.recheckAll")}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">{t("cc.permScreen")}</span>
                        <span
                          className={
                            info?.screen ? "cc-badge ok" : "cc-badge warn"
                          }
                        >
                          {info?.screen ? t("common.allow") : t("common.unauthorized")}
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
                          {info?.screen ? t("common.recheck") : t("common.authorize")}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">{t("cc.permAx")}</span>
                        <span
                          className={info?.ax ? "cc-badge ok" : "cc-badge warn"}
                        >
                          {info?.ax ? t("common.allow") : t("common.unauthorized")}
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
                          {info?.ax ? t("common.recheck") : t("common.authorize")}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">{t("cc.permMic")}</span>
                        <span
                          className={
                            info?.mic ? "cc-badge ok" : "cc-badge warn"
                          }
                        >
                          {info?.mic ? t("common.allow") : t("common.unauthorized")}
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
                          {info?.mic ? t("common.recheck") : t("common.authorize")}
                        </button>
                      </div>
                      <div className="cc-perm-row">
                        <span className="cc-perm-name">{t("cc.permSecureInput")}</span>
                        <span
                          className={
                            info?.secureInput
                              ? "cc-badge amber"
                              : "cc-badge ok"
                          }
                        >
                          {info?.secureInput ? t("cc.secureInputOn") : t("cc.secureInputOk")}
                        </span>
                        <button
                          type="button"
                          className="cc-action"
                          onClick={() => void refresh()}
                        >
                          {t("common.recheck")}
                        </button>
                      </div>
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>{t("cc.interactionTitle")}</h4>
                      </div>
                      <div className="row">
                        <span>{t("cc.language")}</span>
                        <div className="modes">
                          {LOCALE_OPTIONS.map((opt) => (
                            <button
                              type="button"
                              key={opt.id}
                              className={locale === opt.id ? "selected" : ""}
                              onClick={() => {
                                setLocale(opt.id);
                                localStorage.setItem(LOCALE_STORAGE_KEY, opt.id);
                              }}
                            >
                              {opt.label}
                            </button>
                          ))}
                        </div>
                      </div>
                      <button
                        type="button"
                        className="row"
                        onClick={() => void call("shortcut").then(refresh)}
                      >
                        <span>{t("cc.shortcut")}</span>
                        <span className="cc-inline-val">
                          {info?.shortcut || t("common.notSet")} <RefreshCw />
                        </span>
                      </button>
                      <div className="row">
                        <span>{t("cc.speed")}</span>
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
                              {[
                                t("cc.speedSlow"),
                                t("cc.speedBalanced"),
                                t("cc.speedFast"),
                              ][i]}
                            </button>
                          ))}
                        </div>
                      </div>
                      <div className="row">
                        <span>{t("cc.dock")}</span>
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
                              {[
                                t("cc.dockLeft"),
                                t("cc.dockCenter"),
                                t("cc.dockRight"),
                              ][x + 1]}
                            </button>
                          ))}
                        </div>
                      </div>
                      <button
                        type="button"
                        className="row"
                        role="switch"
                        aria-checked={hideFromCapture}
                        title={t("cc.hideCaptureHint")}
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
                          <span>{t("cc.hideCapture")}</span>
                          <small className="cc-row-sub">
                            {t("cc.hideCaptureHint")}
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
                        <h4>{t("cc.offlineVoiceTitle")}</h4>
                      </div>
                      <p className="cc-note">
                        {t("cc.offlineVoiceDesc")}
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
                        <span>{t("cc.offlineVoiceWav")}</span>
                        <FileText />
                      </button>
                    </div>

                    {s.timing && (
                      <div className="cc-card">
                        <div className="cc-card-head">
                          <h4>{t("cc.timingTitle")}</h4>
                        </div>
                        <p className="cc-note">{s.timing}</p>
                      </div>
                    )}
                  </>
                ) : (
                  <>
                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>{t("cc.gatewayTitle")}</h4>
                      </div>
                      <div className="cc-preset-row" style={{ display: "flex", flexWrap: "wrap", gap: 6, padding: "0 0 8px" }}>
                        {[
                          { label: "Local", url: "http://127.0.0.1:3425/v1" },
                          { label: "OpenAI", url: "https://api.openai.com/v1" },
                          { label: "DeepSeek", url: "https://api.deepseek.com/v1" },
                          { label: "OpenRouter", url: "https://openrouter.ai/api/v1" },
                          { label: "Ollama", url: "http://127.0.0.1:11434/v1" },
                        ].map((preset) => (
                          <button
                            key={preset.label}
                            type="button"
                            className="base-apply"
                            style={{ padding: "3px 8px", fontSize: 11, opacity: info?.base === preset.url ? 1 : 0.72 }}
                            onClick={() => void applyBaseUrl(preset.url)}
                          >
                            {preset.label}
                          </button>
                        ))}
                      </div>
                      <div className="base-row cc-base-row">
                        <input
                          className="base-input"
                          aria-label={t("cc.baseUrlLabel")}
                          placeholder={t("cc.baseUrlPlaceholder")}
                          value={baseInput}
                          onChange={(e) => setBaseInput(e.target.value)}
                        />
                        <button
                          className="base-apply"
                          type="button"
                          onClick={() => void applyBaseUrl()}
                        >
                          {t("cc.applyBaseUrl")}
                        </button>
                      </div>
                      <label className="row">
                        <span>{t("cc.useSystemProxy")}</span>
                        <input
                          type="checkbox"
                          checked={useProxy}
                          onChange={(e) => {
                            const next = e.target.checked;
                            setUseProxy(next);
                            void saveModelConfig({ useSystemProxy: next });
                          }}
                        />
                      </label>
                      <label className="row">
                        <span>{t("cc.timeoutSecs")}</span>
                        <input
                          className="cc-model-input"
                          type="number"
                          min={5}
                          max={300}
                          value={timeoutInput}
                          onChange={(e) => setTimeoutInput(Number(e.target.value) || 30)}
                          onBlur={() =>
                            void saveModelConfig({
                              timeoutSecs: Math.max(5, Math.min(300, Math.round(timeoutInput || 30))),
                            })
                          }
                        />
                      </label>
                      <button
                        type="button"
                        className="row"
                        onClick={() => void key()}
                      >
                        <span>
                          <KeyRound />
                          {info?.env ? t("cc.useEnvKey") : t("cc.setKeychainKey")}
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
                          {loading ? t("cc.detecting") : t("cc.checkModels")}
                          <RefreshCw className={loading ? "spin" : ""} />
                        </span>
                      </button>
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>{t("cc.rolesTitle")}</h4>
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
                      {info?.providers?.filter(p =>
                        p.baseUrl !== info.base && roles.some(role => roleBindings[role]?.providerId === p.id)
                      ).map(p => (
                        <button type="button" key={p.id} className="row" title={p.baseUrl}
                          onClick={() => void call("prompt_provider_key", { providerId: p.id })}>
                          <span><KeyRound />{p.name} · {t("cc.setKeychainKey")}</span>
                          <ChevronRight />
                        </button>
                      ))}
                      {roles.map((role, i) => (
                        <label key={role} className="row" style={{ gap: 6 }}>
                          <span>
                            {[
                              t("cc.rolePrimary"),
                              t("cc.roleVerifier"),
                              t("cc.roleFallback"),
                            ][i]}
                          </span>
                          {(info?.providers?.length ?? 0) > 0 && (
                            <select
                              aria-label={`${role} provider`}
                              style={{ fontSize: 11, maxWidth: 88, borderRadius: 6, padding: "2px 4px" }}
                              value={roleBindings[role]?.providerId ?? ""}
                              onChange={(e) =>
                                void saveRoleBinding(role, e.target.value, routes[role])
                              }
                            >
                              <option value="">{t("cc.providerDefault")}</option>
                              {(info?.providers ?? []).map((p) => (
                                <option key={p.id} value={p.id}>
                                  {p.name}
                                </option>
                              ))}
                            </select>
                          )}
                          <input
                            className="cc-model-input"
                            list="model-ids"
                            value={routes[role]}
                            onChange={(e) => editRoute(role, e.target.value)}
                            onBlur={() => {
                              if (!validModel(routes[role])) {
                                editRoute(
                                  role,
                                  localStorage.getItem("model." + role) ||
                                    defaults[role],
                                );
                              } else if (roleBindings[role]?.providerId) {
                                void saveRoleBinding(role, roleBindings[role]!.providerId, routes[role]);
                              }
                            }}
                          />
                          {models && !roleBindings[role] && (
                            <span className="cc-model-check">
                              {models.ids.includes(routes[role])
                                ? "✓"
                                : t("common.notListed")}
                            </span>
                          )}
                        </label>
                      ))}
                      <label className="row">
                        <span>{t("cc.roleAsr")}</span>
                        <input
                          className="cc-model-input"
                          list="model-ids"
                          value={asrInput}
                          onChange={(e) => setAsrInput(e.target.value)}
                          onBlur={() => {
                            if (validModel(asrInput)) void saveModelConfig({ asrModel: asrInput });
                            else if (info?.asrModel) setAsrInput(info.asrModel);
                          }}
                        />
                      </label>
                      <label className="row">
                        <span>{t("cc.roleRank")}</span>
                        <input
                          className="cc-model-input"
                          list="model-ids"
                          value={rankInput}
                          onChange={(e) => setRankInput(e.target.value)}
                          onBlur={() => {
                            if (validModel(rankInput)) void saveModelConfig({ rankModel: rankInput });
                            else if (info?.rankModel) setRankInput(info.rankModel);
                          }}
                        />
                      </label>
                      <button
                        type="button"
                        className="row"
                        onClick={() =>
                          roles.forEach((role) => editRoute(role, defaults[role]))
                        }
                      >
                        <span>{t("cc.resetModels")}</span>
                        <RefreshCw />
                      </button>
                      {setting(
                        "backup",
                        backup,
                        setBackup,
                        t("cc.allowBackup"),
                      )}
                    </div>

                    <div className="cc-card">
                      <div className="cc-card-head">
                        <h4>{t("cc.gatewayCapsTitle")}</h4>
                      </div>
                      {setting(
                        "voice",
                        cloud,
                        setCloud,
                        t("cc.capVoice"),
                      )}
                      {setting(
                        "rank",
                        rank,
                        setRank,
                        t("cc.capRank"),
                      )}
                      {setting(
                        "webAllowed",
                        webAllowed,
                        setWebAllowed,
                        t("cc.capWebAllowed"),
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
                <span>{t("replay.banner")}</span>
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
                      {t("replay.prev")}
                    </button>
                    <span className="replay-counter">
                      {activeFrame === null
                        ? t("replay.allFrames", { count: trace.length })
                        : t("replay.frameOf", { current: activeFrame + 1, total: trace.length })}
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
                      {t("replay.next")}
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
                      {activeFrame === null ? t("replay.stepMode") : t("replay.expandAll")}
                    </button>
                  </div>
                  {activeFrame !== null && (
                    <div className="replay-dots" role="tablist" aria-label={t("replay.frameIndexLabel")}>
                      {trace.map((entry, idx) => (
                        <button
                          key={`${entry.atMs}-${idx}`}
                          type="button"
                          className={
                            idx === activeFrame ? "replay-dot active" : "replay-dot"
                          }
                          onClick={() => setReplayIndex(idx)}
                          title={t("replay.frameTitle", { index: idx + 1, stage: entry.stage })}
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
                  {t("replay.empty")}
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
                      <span>{t("risk.badge")}</span>
                    </div>
                  )}
                  <blockquote>{s.recovery.instruction}</blockquote>
                  <p>{t("recover.page", { address: s.recovery.address })}</p>
                  <p>
                    {s.recovery.draft
                      ? t("recover.scopeDraft")
                      : t("recover.scopeReadOnly")}
                  </p>
                  {s.recovery.activate && (
                    <p>{t("recover.activate", { app: s.recovery.activate })}</p>
                  )}
                  <p className="scope">
                    <ShieldCheck />
                    {t("recover.warning")}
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
                    {isHighRiskConfirm && !confirmArmed ? t("risk.countdown") : t("recover.confirm")}
                    <CornerDownLeft />
                  </button>
                  <button
                    className="row"
                    onClick={async () => {
                      await call("discard_recovery");
                      go("home");
                    }}
                  >
                    {t("recover.discard")}
                  </button>
                </>
              ) : (
                <p>{t("recover.invalid")}</p>
              )}
            </section>
          )}
          {page === "web" && (
            <section className={isHighRiskConfirm ? "high-risk-panel" : undefined}>
              {isHighRiskConfirm && (
                <div className="high-risk-badge">
                  <AlertTriangle />
                  <span>{t("risk.badge")}</span>
                </div>
              )}
              <blockquote>{text}</blockquote>
              <p>{t("web.intro", { base: destinations(true) })}</p>
              <p>
                {t("web.models", { primary: routes.primary, verifier: routes.verifier })}
                {backup ? t("web.modelsFallback", { fallback: routes.fallback }) : ""}
              </p>
              {draft && <p>{t("web.draftNote")}</p>}
              {activate && <p>{t("web.activateNote", { app: activate })}</p>}
              <p className="scope"><ShieldCheck />{t("web.scope")}</p>
              <div className="group">{setting("webAllowed",webAllowed,setWebAllowed,t("web.autoAllow"))}</div>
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
                  ? t("risk.countdown")
                  : activate
                    ? t("web.confirmActivate")
                    : draft
                      ? t("web.confirmDraft")
                      : t("web.confirmStart")}
                <CornerDownLeft />
              </button>
            </section>
          )}
          {page === "consent" && (
            <section className={isHighRiskConfirm ? "high-risk-panel" : undefined}>
              {isHighRiskConfirm && (
                <div className="high-risk-badge">
                  <AlertTriangle />
                  <span>{t("risk.badge")}</span>
                </div>
              )}
              <div className="review">
                <TargetIcon target={target} />
                <strong>{target?.app}</strong>
                <span>{target?.title}</span>
              </div>
              <blockquote>{text}</blockquote>
              <p>
                {t("consent.intro", {
                  base: destinations(false),
                  primary: routes.primary,
                  fallback: backup ? t("consent.fallbackOr", { fallback: routes.fallback }) : "",
                })}
              </p>
              <p className="scope">
                <ShieldCheck />
                {execute
                  ? t("consent.scopeExecute")
                  : t("consent.scopeGuide")}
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
                  ? t("risk.countdown")
                  : execute
                    ? t("consent.confirmExecute")
                    : t("consent.confirmGuide")}
                <CornerDownLeft />
              </button>
            </section>
          )}
          {page === "audio" && (
            <section>
              <p>
                {t("audio.intro", { base: info?.base ?? "" })}
                {execute
                  ? t("audio.executeNote")
                  : t("audio.guideNote")}
              </p>
              <button
                className="primary"
                onClick={() => {
                  go("home");
                  void call("voice", { cloud: true, execute, rank });
                }}
              >
                <Mic />
                {t("audio.confirm")}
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
