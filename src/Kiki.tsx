import { useEffect, useState } from "react";

// Cell order of the 4 × 2 transparent sprite sheet.
const frames = {
  sleep: "休眠",
  ready: "已唤醒",
  listen: "聆听中",
  draft: "编辑指令",
  ask: "等待确认",
  work: "处理中",
  done: "已完成",
  error: "未完成",
};
type Mood = keyof typeof frames;

export function useKiki(
  phase: string,
  page: string,
  hasText: boolean,
  focused: boolean,
  notice: string,
): Mood {
  const [quiet, setQuiet] = useState(false);
  useEffect(() => {
    setQuiet(false);
    if (phase !== "done" && (phase !== "idle" || hasText)) return;
    if (phase === "done") {
      const timer = window.setTimeout(() => setQuiet(true), 3400);
      return () => clearTimeout(timer);
    }
    let timer: number;
    const wake = () => {
      setQuiet(false);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => setQuiet(true), 30000);
    };
    wake();
    window.addEventListener("pointerdown", wake);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("pointerdown", wake);
    };
  }, [phase, page, hasText, focused, notice]);

  if (notice) return "error";
  if (["consent", "audio", "web", "windows"].includes(page)) return "ask";
  if (phase === "error") return "error";
  if (["ask", "paused"].includes(phase)) return "ask";
  if (["starting", "listen"].includes(phase)) return "listen";
  if (["observe", "plan", "act", "check", "launch", "music", "asr"].includes(phase)) return "work";
  if (phase === "marked" || (phase === "done" && !quiet)) return "done";
  if (phase === "draft" || hasText) return "draft";
  return focused && !quiet ? "ready" : "sleep";
}

export function Kiki({ mood }: { mood: Mood }) {
  const index = Object.keys(frames).indexOf(mood);
  return (
    <span
      className="kiki"
      data-mood={mood}
      role="img"
      aria-label={`Kiki · ${frames[mood]}`}
      style={{ backgroundPosition: `${(index % 4) * 100 / 3}% ${index >= 4 ? 100 : 0}%` }}
    />
  );
}
