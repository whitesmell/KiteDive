import { useEffect, useState } from "react";
import { type Locale, type MessageKey, translate } from "./i18n";

// Cell order of the 4 × 2 transparent sprite sheet.
const frameKeys: Record<string, MessageKey> = {
  sleep: "kiki.sleep",
  ready: "kiki.ready",
  listen: "kiki.listen",
  draft: "kiki.draft",
  ask: "kiki.ask",
  work: "kiki.work",
  done: "kiki.done",
  error: "kiki.error",
};
const frameOrder = Object.keys(frameKeys);
type Mood = "sleep" | "ready" | "listen" | "draft" | "ask" | "work" | "done" | "error";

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

export function Kiki({ mood, locale = "zh-CN" }: { mood: Mood; locale?: Locale }) {
  const index = frameOrder.indexOf(mood);
  return (
    <span
      className="kiki"
      data-mood={mood}
      role="img"
      aria-label={`Kiki · ${translate(locale, frameKeys[mood])}`}
      style={{ backgroundPosition: `${(index % 4) * 100 / 3}% ${index >= 4 ? 100 : 0}%` }}
    />
  );
}
