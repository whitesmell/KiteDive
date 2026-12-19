#![allow(dead_code)]
//! C-guard (Interim ASR Guard) and E (Independent Voice Barge-In Control).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// Guard for local-only interim ASR preview inference.
///
/// Guarantees:
/// - Defaults to disabled (`enabled = false`) for safe rollback.
/// - Enforces at most 1 inference in flight at a time via RAII [`InferencePermit`].
/// - Rejects stale utterance generations and non-monotonic sequence numbers (0 stale write-backs).
/// - Local failures or cancellations never escalate to cloud; they simply invalidate local preview state.
pub struct InterimAsrGuard {
    enabled: AtomicBool,
    in_flight: AtomicBool,
    current_gen: AtomicU64,
    latest_seq: AtomicU64,
    latest_text: Mutex<Option<String>>,
}

/// RAII permit guaranteeing `in_flight` is released on drop (even on panic or early error return).
pub struct InferencePermit<'a> {
    guard: &'a InterimAsrGuard,
    utterance_gen: u64,
    seq: u64,
}

impl<'a> InferencePermit<'a> {
    pub fn utterance_gen(&self) -> u64 {
        self.utterance_gen
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }
}

impl Drop for InferencePermit<'_> {
    fn drop(&mut self) {
        self.guard.in_flight.store(false, Ordering::Release);
    }
}

impl Default for InterimAsrGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl InterimAsrGuard {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            in_flight: AtomicBool::new(false),
            current_gen: AtomicU64::new(0),
            latest_seq: AtomicU64::new(0),
            latest_text: Mutex::new(None),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
        if !enabled {
            self.cancel_utterance();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub fn current_gen(&self) -> u64 {
        self.current_gen.load(Ordering::Acquire)
    }

    pub fn is_in_flight(&self) -> bool {
        self.in_flight.load(Ordering::Acquire)
    }

    pub fn latest_text(&self) -> Option<String> {
        let guard = self
            .latest_text
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.clone()
    }

    /// Starts a new utterance, advancing generation and invalidating all previous candidates.
    pub fn begin_utterance(&self) -> u64 {
        let mut text_guard = self
            .latest_text
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let next_gen = self.current_gen.fetch_add(1, Ordering::AcqRel) + 1;
        self.latest_seq.store(0, Ordering::Release);
        *text_guard = None;
        next_gen
    }

    /// Attempts to acquire the single in-flight inference slot for `(utterance_gen, seq)`.
    ///
    /// Enforces:
    /// - `enabled == true`
    /// - `utterance_gen == current_gen` (and non-zero)
    /// - `seq > latest_seq` (and non-zero)
    /// - at most 1 inference in flight
    pub fn try_acquire_inference(&self, utterance_gen: u64, seq: u64) -> Option<InferencePermit<'_>> {
        if !self.is_enabled()
            || utterance_gen == 0
            || seq == 0
            || utterance_gen != self.current_gen.load(Ordering::Acquire)
            || seq <= self.latest_seq.load(Ordering::Acquire)
        {
            return None;
        }
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return None;
        }
        // Re-verify after acquiring to prevent TOCTOU with begin/cancel/disable.
        if !self.is_enabled()
            || utterance_gen != self.current_gen.load(Ordering::Acquire)
            || seq <= self.latest_seq.load(Ordering::Acquire)
        {
            self.in_flight.store(false, Ordering::Release);
            return None;
        }
        Some(InferencePermit {
            guard: self,
            utterance_gen,
            seq,
        })
    }

    /// Commits read-only preview text if and only if `enabled == true`, `utterance_gen == current_gen`,
    /// and `seq > latest_seq`. Returns `false` on stale generation or non-monotonic sequence (0 stale write-backs).
    pub fn commit_candidate(&self, utterance_gen: u64, seq: u64, text: String) -> bool {
        let mut text_guard = self
            .latest_text
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !self.is_enabled()
            || utterance_gen == 0
            || seq == 0
            || utterance_gen != self.current_gen.load(Ordering::Acquire)
            || seq <= self.latest_seq.load(Ordering::Acquire)
        {
            return false;
        }
        self.latest_seq.store(seq, Ordering::Release);
        *text_guard = Some(text);
        true
    }

    /// Cancels the active utterance, advancing generation and clearing preview text.
    /// Local failure/cancellation never escalates to cloud.
    pub fn cancel_utterance(&self) {
        let mut text_guard = self
            .latest_text
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.current_gen.fetch_add(1, Ordering::AcqRel);
        self.latest_seq.store(0, Ordering::Release);
        *text_guard = None;
    }
}

/// Classified voice barge-in command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BargeInCommand {
    Pause,
    Stop,
    Resume,
    SwitchSong(String),
    Draft(String),
}

/// Outcome of handling a voice barge-in utterance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BargeInOutcome {
    pub command: BargeInCommand,
    pub paused_playback_gen: Option<u64>,
    pub reobserve_required: bool,
    pub status_note: String,
}

/// Independent listening lifecycle and barge-in controller.
///
/// - `enabled` defaults to `false` until live-verified.
/// - `voice_gen` evolves independently of `active_playback_gen`.
/// - When new speech is detected while enabled and a playback task is active, delivery is paused
///   and the active playback generation is invalidated immediately so old tasks emit 0 late actions.
pub struct VoiceBargeIn {
    enabled: AtomicBool,
    voice_gen: AtomicU64,
    active_playback_gen: AtomicU64,
    paused_delivery: AtomicBool,
}

impl Default for VoiceBargeIn {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceBargeIn {
    pub fn new() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            voice_gen: AtomicU64::new(0),
            active_playback_gen: AtomicU64::new(0),
            paused_delivery: AtomicBool::new(false),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    /// Starts a new independent voice listening generation without altering playback generation.
    pub fn begin_voice_session(&self) -> u64 {
        self.voice_gen.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub fn voice_gen(&self) -> u64 {
        self.voice_gen.load(Ordering::Acquire)
    }

    /// Registers an active playback task generation and clears the paused-delivery latch.
    pub fn set_active_playback_gen(&self, playback_gen: u64) {
        self.active_playback_gen.store(playback_gen, Ordering::Release);
        self.paused_delivery.store(false, Ordering::Release);
    }

    pub fn clear_active_playback(&self) {
        self.active_playback_gen.store(0, Ordering::Release);
        self.paused_delivery.store(false, Ordering::Release);
    }

    pub fn active_playback_gen(&self) -> u64 {
        self.active_playback_gen.load(Ordering::Acquire)
    }

    pub fn is_delivery_paused(&self) -> bool {
        self.paused_delivery.load(Ordering::Acquire)
    }

    /// Returns `true` only if `playback_gen` is still the active generation and delivery is not paused.
    pub fn can_deliver(&self, playback_gen: u64) -> bool {
        playback_gen > 0
            && self.active_playback_gen.load(Ordering::Acquire) == playback_gen
            && !self.paused_delivery.load(Ordering::Acquire)
    }

    /// Classifies an utterance into an explicit barge-in control command or a safe `Draft`.
    pub fn classify_command(text: &str) -> BargeInCommand {
        let trimmed = text.trim();
        let clean = trimmed
            .trim_end_matches(['。', '！', '!', '.', '，', ',', '？', '?'])
            .trim();
        if clean.is_empty() {
            return BargeInCommand::Draft(String::new());
        }
        match clean {
            "暂停" | "暂停播放" | "停一下" | "先停一下" => return BargeInCommand::Pause,
            "停止" | "停止播放" | "别放了" | "不要放了" | "取消播放" => {
                return BargeInCommand::Stop
            }
            "继续" | "继续播放" | "恢复播放" => return BargeInCommand::Resume,
            _ => {}
        }
        if let Some(after_marker) = ["换成", "改成", "换一首", "改为", "换为", "改播"]
            .iter()
            .find_map(|prefix| clean.strip_prefix(prefix))
            .map(str::trim_start)
        {
            let target = ["播放", "放一首", "听"]
                .iter()
                .find_map(|verb| after_marker.strip_prefix(verb))
                .map(str::trim_start)
                .unwrap_or(after_marker);
            let title = [('《', '》'), ('“', '”'), ('「', '」')]
                .into_iter()
                .find_map(|(a, b)| target.strip_prefix(a)?.strip_suffix(b))
                .unwrap_or(target)
                .trim();
            if !title.is_empty()
                && title.chars().count() <= 45
                && !Self::contains_disallowed_switch_phrase(title)
            {
                return BargeInCommand::SwitchSong(title.to_owned());
            }
        }
        BargeInCommand::Draft(trimmed.to_owned())
    }

    fn contains_disallowed_switch_phrase(title: &str) -> bool {
        let compact: String = title.split_whitespace().collect();
        [
            "改成",
            "换成",
            "改为",
            "换为",
            "改播",
            "不要播放",
            "取消播放",
            "算了",
            "不用改",
            "不要改",
            "别改",
            "别换",
        ]
        .iter()
        .any(|marker| compact.contains(marker))
    }

    /// Called immediately when new speech is detected.
    ///
    /// When enabled and a playback task is active, atomically invalidates `active_playback_gen`,
    /// sets `paused_delivery = true`, and returns the paused `playback_gen` so old tasks cannot
    /// emit any further actions.
    pub fn on_new_speech_detected(&self) -> Option<u64> {
        if !self.is_enabled() {
            return None;
        }
        let prev = self.active_playback_gen.swap(0, Ordering::AcqRel);
        if prev > 0 {
            self.paused_delivery.store(true, Ordering::Release);
            Some(prev)
        } else {
            None
        }
    }

    /// Handles a finalized barge-in utterance and produces an honest status outcome.
    ///
    /// - Sets `reobserve_required = true` for `Resume` and `SwitchSong`.
    /// - When `already_dispatched` is `true`, `status_note` explicitly reports the actual state
    ///   and NEVER promises undo.
    pub fn handle_utterance(&self, text: &str, already_dispatched: bool) -> BargeInOutcome {
        let command = Self::classify_command(text);
        let paused_playback_gen = self.on_new_speech_detected();
        let reobserve_required = matches!(
            command,
            BargeInCommand::Resume | BargeInCommand::SwitchSong(_)
        );
        let status_note = match (&command, already_dispatched) {
            (BargeInCommand::Pause, true) => {
                "先前操作已下发，无法撤销；已停止后续下发并记录暂停意图。".to_owned()
            }
            (BargeInCommand::Pause, false) => "已暂停未下发的后续播放动作。".to_owned(),
            (BargeInCommand::Stop, true) => {
                "先前操作已下发，无法撤销；已停止后续下发并终止当前播放任务。".to_owned()
            }
            (BargeInCommand::Stop, false) => "已取消未下发的后续播放动作。".to_owned(),
            (BargeInCommand::Resume, true) => {
                "先前操作已下发，需先重新核对当前播放状态后再继续播放。".to_owned()
            }
            (BargeInCommand::Resume, false) => {
                "需重新核对当前播放状态后再继续播放。".to_owned()
            }
            (BargeInCommand::SwitchSong(title), true) => format!(
                "先前操作已下发，无法撤销；已中止旧任务，需重新核对状态后再切换至《{title}》。"
            ),
            (BargeInCommand::SwitchSong(title), false) => {
                format!("已中止旧任务，需重新核对当前状态后再切换至《{title}》。")
            }
            (BargeInCommand::Draft(_), true) => {
                "先前操作已下发，无法撤销；新语音已保留为草稿。".to_owned()
            }
            (BargeInCommand::Draft(_), false) => "已保留为草稿，未执行播放切换。".to_owned(),
        };
        BargeInOutcome {
            command,
            paused_playback_gen,
            reobserve_required,
            status_note,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    #[test]
    fn interim_guard_defaults_disabled_and_rejects_acquire() {
        let guard = InterimAsrGuard::new();
        assert!(!guard.is_enabled());
        let gen = guard.begin_utterance();
        assert_eq!(gen, 1);
        assert!(guard.try_acquire_inference(gen, 1).is_none());
        assert!(!guard.commit_candidate(gen, 1, "光辉岁月".into()));
        assert_eq!(guard.latest_text(), None);
    }

    #[test]
    fn interim_guard_enforces_single_in_flight_and_drops_on_panic() {
        let guard = InterimAsrGuard::new();
        guard.set_enabled(true);
        let gen = guard.begin_utterance();

        let permit = guard.try_acquire_inference(gen, 1).expect("first permit");
        assert!(guard.is_in_flight());
        assert_eq!(permit.utterance_gen(), gen);
        assert_eq!(permit.seq(), 1);
        // Second concurrent acquire MUST fail
        assert!(guard.try_acquire_inference(gen, 2).is_none());
        drop(permit);
        assert!(!guard.is_in_flight());

        // Panic while holding permit MUST still release in_flight via Drop
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _permit = guard
                .try_acquire_inference(gen, 2)
                .expect("permit before panic");
            assert!(guard.is_in_flight());
            panic!("simulated local ASR error");
        }));
        assert!(result.is_err());
        assert!(!guard.is_in_flight());

        // Subsequent acquire succeeds cleanly
        let permit3 = guard
            .try_acquire_inference(gen, 3)
            .expect("permit after panic");
        drop(permit3);
    }

    #[test]
    fn interim_guard_rejects_stale_gen_and_out_of_order_seq() {
        let guard = InterimAsrGuard::new();
        guard.set_enabled(true);
        let gen1 = guard.begin_utterance();

        assert!(guard.commit_candidate(gen1, 2, "播放光辉".into()));
        assert_eq!(guard.latest_text().as_deref(), Some("播放光辉"));

        // Stale or duplicate seq rejected (0 stale write-backs)
        assert!(!guard.commit_candidate(gen1, 2, "重复".into()));
        assert!(!guard.commit_candidate(gen1, 1, "过期".into()));
        assert!(guard.try_acquire_inference(gen1, 2).is_none());
        assert_eq!(guard.latest_text().as_deref(), Some("播放光辉"));

        // Newer seq accepted
        assert!(guard.commit_candidate(gen1, 3, "播放光辉岁月".into()));
        assert_eq!(guard.latest_text().as_deref(), Some("播放光辉岁月"));

        // New utterance invalidates all previous generation candidates
        let gen2 = guard.begin_utterance();
        assert_eq!(gen2, gen1 + 1);
        assert_eq!(guard.latest_text(), None);
        assert!(guard.try_acquire_inference(gen1, 4).is_none());
        assert!(!guard.commit_candidate(gen1, 4, "旧句迟到".into()));
        assert_eq!(guard.latest_text(), None);

        // Cancel utterance advances gen and clears preview
        assert!(guard.commit_candidate(gen2, 1, "海阔天空".into()));
        guard.cancel_utterance();
        assert_eq!(guard.latest_text(), None);
        assert!(!guard.commit_candidate(gen2, 2, "取消后迟到".into()));
    }

    #[test]
    fn barge_in_defaults_disabled_and_keeps_voice_gen_independent() {
        let barge = VoiceBargeIn::new();
        assert!(!barge.is_enabled());

        barge.set_active_playback_gen(42);
        let v1 = barge.begin_voice_session();
        let v2 = barge.begin_voice_session();
        assert_eq!(v1, 1);
        assert_eq!(v2, 2);
        assert_eq!(barge.active_playback_gen(), 42);
        assert!(barge.can_deliver(42));

        // While disabled, new speech does not pause playback
        assert_eq!(barge.on_new_speech_detected(), None);
        assert_eq!(barge.active_playback_gen(), 42);
        assert!(!barge.is_delivery_paused());
    }

    #[test]
    fn barge_in_pauses_and_invalidates_active_playback_on_new_speech() {
        let barge = VoiceBargeIn::new();
        barge.set_enabled(true);
        barge.set_active_playback_gen(99);
        assert!(barge.can_deliver(99));

        // First speech detection pauses delivery and invalidates gen 99
        assert_eq!(barge.on_new_speech_detected(), Some(99));
        assert!(barge.is_delivery_paused());
        assert_eq!(barge.active_playback_gen(), 0);
        // Old task late actions are 0
        assert!(!barge.can_deliver(99));
        // Second call is idempotent
        assert_eq!(barge.on_new_speech_detected(), None);
    }

    #[test]
    fn barge_in_command_classification() {
        assert_eq!(VoiceBargeIn::classify_command("暂停"), BargeInCommand::Pause);
        assert_eq!(
            VoiceBargeIn::classify_command("停一下。"),
            BargeInCommand::Pause
        );
        assert_eq!(VoiceBargeIn::classify_command("停止"), BargeInCommand::Stop);
        assert_eq!(
            VoiceBargeIn::classify_command("别放了！"),
            BargeInCommand::Stop
        );
        assert_eq!(
            VoiceBargeIn::classify_command("取消播放"),
            BargeInCommand::Stop
        );
        assert_eq!(
            VoiceBargeIn::classify_command("继续"),
            BargeInCommand::Resume
        );
        assert_eq!(
            VoiceBargeIn::classify_command("继续播放"),
            BargeInCommand::Resume
        );
        assert_eq!(
            VoiceBargeIn::classify_command("恢复播放"),
            BargeInCommand::Resume
        );
        assert_eq!(
            VoiceBargeIn::classify_command("换成海阔天空"),
            BargeInCommand::SwitchSong("海阔天空".into())
        );
        assert_eq!(
            VoiceBargeIn::classify_command("改成《我的祖国》"),
            BargeInCommand::SwitchSong("我的祖国".into())
        );
        assert_eq!(
            VoiceBargeIn::classify_command("换一首播放真的爱你"),
            BargeInCommand::SwitchSong("真的爱你".into())
        );

        // Negations, half-sentences, and ambiguous text fall back to Draft
        for draft in [
            "换成",
            "换一首",
            "不要换成海阔天空",
            "别改成海阔天空",
            "换成海阔天空改成真的爱你",
            "今天天气不错",
        ] {
            assert_eq!(
                VoiceBargeIn::classify_command(draft),
                BargeInCommand::Draft(draft.to_owned())
            );
        }
    }

    #[test]
    fn barge_in_handle_utterance_honesty_and_reobserve_flags() {
        let barge = VoiceBargeIn::new();
        barge.set_enabled(true);
        barge.set_active_playback_gen(7);

        let switch = barge.handle_utterance("换成海阔天空", true);
        assert_eq!(switch.command, BargeInCommand::SwitchSong("海阔天空".into()));
        assert_eq!(switch.paused_playback_gen, Some(7));
        assert!(switch.reobserve_required);
        assert!(switch.status_note.contains("已下发"));
        assert!(switch.status_note.contains("无法撤销"));
        assert!(!switch.status_note.contains("已撤销"));

        let resume = barge.handle_utterance("继续播放", false);
        assert_eq!(resume.command, BargeInCommand::Resume);
        assert_eq!(resume.paused_playback_gen, None);
        assert!(resume.reobserve_required);

        let pause = barge.handle_utterance("暂停", true);
        assert_eq!(pause.command, BargeInCommand::Pause);
        assert!(!pause.reobserve_required);
        assert!(pause.status_note.contains("已下发"));
        assert!(pause.status_note.contains("无法撤销"));

        let stop = barge.handle_utterance("别放了", false);
        assert_eq!(stop.command, BargeInCommand::Stop);
        assert!(!stop.reobserve_required);

        let draft = barge.handle_utterance("随便聊聊", true);
        assert_eq!(draft.command, BargeInCommand::Draft("随便聊聊".into()));
        assert!(!draft.reobserve_required);
        assert!(draft.status_note.contains("已下发"));
        assert!(draft.status_note.contains("无法撤销"));
    }
}
