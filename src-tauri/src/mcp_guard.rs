#![allow(dead_code)]

//! MCP `ObserveFirstGuard`: 30s single-use observation UUID + version optimistic lock.
//!
//! Enforces an observe-before-act protocol for mutating MCP actions:
//! 1. Every mutating action must present a non-empty observation UUID (100% blind-action rejection).
//! 2. Each observation token is atomically consumed on first verification attempt (single-use).
//! 3. Tokens expire after a configurable TTL (default 30 seconds).
//! 4. Tokens are bound to both `target_id` and `version` (optimistic concurrency lock).

use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Default time-to-live for an observation token (30 seconds).
pub const DEFAULT_OBSERVE_TTL: Duration = Duration::from_secs(30);

/// Maximum number of pending observation tokens retained concurrently.
pub const MAX_PENDING_OBSERVATIONS: usize = 256;

/// Token issued when an MCP client observes a target at a specific state version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationToken {
    pub uuid: String,
    pub target_id: String,
    pub version: u64,
}

/// Failure reasons returned by [`ObserveFirstGuard::verify_and_consume`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardError {
    /// Action attempted without providing an observation UUID (blind action).
    MissingObservation,
    /// Observation UUID was never issued, already consumed, invalidated, or evicted.
    UnknownOrReused,
    /// Observation UUID exceeded its configured TTL.
    Expired,
    /// Observation UUID was issued for a different target than the action's target.
    TargetMismatch { expected: String, actual: String },
    /// Target state version changed since the observation was recorded.
    VersionDrift { expected: u64, actual: u64 },
}

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GuardError::MissingObservation => {
                write!(
                    f,
                    "缺少观测凭证 (MissingObservation): 执行操作前必须先进行观测并携带有效的 observation UUID"
                )
            }
            GuardError::UnknownOrReused => {
                write!(
                    f,
                    "无效或已消费的观测凭证 (UnknownOrReused): 该 observation UUID 不存在、已被使用或已失效，请重新观测"
                )
            }
            GuardError::Expired => {
                write!(
                    f,
                    "观测凭证已过期 (Expired): 该 observation UUID 已超过有效时间窗口，请重新观测"
                )
            }
            GuardError::TargetMismatch { expected, actual } => {
                write!(
                    f,
                    "观测目标不匹配 (TargetMismatch): 凭证绑定目标为 `{expected}`，但当前操作目标为 `{actual}`"
                )
            }
            GuardError::VersionDrift { expected, actual } => {
                write!(
                    f,
                    "目标状态版本漂移 (VersionDrift): 观测时版本为 {expected}，当前版本为 {actual}，请重新观测后再操作"
                )
            }
        }
    }
}

impl Error for GuardError {}

#[derive(Clone, Debug)]
struct ObservationRecord {
    target_id: String,
    version: u64,
    issued_at: Instant,
}

#[derive(Debug, Default)]
struct GuardState {
    records: HashMap<String, ObservationRecord>,
    order: VecDeque<String>,
}

/// Thread-safe guard enforcing observe-first semantics with single-use UUID tokens,
/// TTL expiration, target binding, and version optimistic locking.
#[derive(Debug)]
pub struct ObserveFirstGuard {
    ttl: Duration,
    state: Mutex<GuardState>,
}

impl Default for ObserveFirstGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl ObserveFirstGuard {
    /// Creates a new guard using [`DEFAULT_OBSERVE_TTL`] (30 seconds).
    pub fn new() -> Self {
        Self::with_ttl(DEFAULT_OBSERVE_TTL)
    }

    /// Creates a new guard with a custom observation TTL.
    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            ttl,
            state: Mutex::new(GuardState::default()),
        }
    }

    /// Records a new observation for `target_id` at `version` and returns a single-use token.
    ///
    /// Expired tokens are pruned first. If the store is still at [`MAX_PENDING_OBSERVATIONS`],
    /// the oldest pending token is evicted before inserting the new one.
    pub fn record_observation(
        &self,
        target_id: impl Into<String>,
        version: u64,
    ) -> ObservationToken {
        let target_id = target_id.into();
        let now = Instant::now();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());

        Self::prune_expired_locked(&mut state, self.ttl, now);

        while state.records.len() >= MAX_PENDING_OBSERVATIONS {
            if let Some(oldest_uuid) = state.order.pop_front() {
                state.records.remove(&oldest_uuid);
            } else {
                // Fallback in case `order` is ever out of sync with `records`.
                let oldest_key = state
                    .records
                    .iter()
                    .min_by_key(|(_, rec)| rec.issued_at)
                    .map(|(k, _)| k.clone());
                if let Some(key) = oldest_key {
                    state.records.remove(&key);
                } else {
                    break;
                }
            }
        }

        let mut uuid = generate_uuid_v4();
        while state.records.contains_key(&uuid) {
            uuid = generate_uuid_v4();
        }

        state.records.insert(
            uuid.clone(),
            ObservationRecord {
                target_id: target_id.clone(),
                version,
                issued_at: now,
            },
        );
        state.order.push_back(uuid.clone());

        ObservationToken {
            uuid,
            target_id,
            version,
        }
    }

    /// Verifies and atomically consumes an observation token before executing a mutating action.
    ///
    /// Checks performed in order:
    /// 1. Rejects `None` or blank UUIDs with [`GuardError::MissingObservation`].
    /// 2. Atomically removes the token under lock; missing tokens fail with [`GuardError::UnknownOrReused`].
    /// 3. Rejects expired tokens with [`GuardError::Expired`].
    /// 4. Rejects target mismatches with [`GuardError::TargetMismatch`].
    /// 5. Rejects version mismatches with [`GuardError::VersionDrift`].
    pub fn verify_and_consume(
        &self,
        uuid: Option<&str>,
        target_id: &str,
        current_version: u64,
    ) -> Result<(), GuardError> {
        let token_uuid = match uuid {
            Some(raw) if !raw.trim().is_empty() => raw.trim(),
            _ => return Err(GuardError::MissingObservation),
        };

        let record = {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let removed = state.records.remove(token_uuid);
            if removed.is_some() {
                state.order.retain(|k| k != token_uuid);
            }
            removed
        }
        .ok_or(GuardError::UnknownOrReused)?;

        if record.issued_at.elapsed() > self.ttl {
            return Err(GuardError::Expired);
        }

        if record.target_id != target_id {
            return Err(GuardError::TargetMismatch {
                expected: record.target_id,
                actual: target_id.to_string(),
            });
        }

        if record.version != current_version {
            return Err(GuardError::VersionDrift {
                expected: record.version,
                actual: current_version,
            });
        }

        Ok(())
    }

    /// Invalidates all pending observation tokens bound to `target_id`.
    pub fn invalidate_target(&self, target_id: &str) {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let state = &mut *guard;
        state.records.retain(|_, rec| rec.target_id != target_id);
        let records = &state.records;
        state.order.retain(|k| records.contains_key(k));
    }

    /// Removes all pending observation tokens.
    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.records.clear();
        state.order.clear();
    }

    /// Returns the number of currently stored pending observation tokens.
    pub fn pending_count(&self) -> usize {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.records.len()
    }

    fn prune_expired_locked(state: &mut GuardState, ttl: Duration, now: Instant) {
        state
            .records
            .retain(|_, rec| now.saturating_duration_since(rec.issued_at) <= ttl);
        let records = &state.records;
        state.order.retain(|k| records.contains_key(k));
    }
}

/// SplitMix64 mixing function for high-avalanche 64-bit pseudo-random state diffusion.
#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Zero-dependency RFC 4122 UUID v4-formatted 128-bit unique token generator.
///
/// Combines wall-clock `SystemTime`, monotonic `Instant` delta, process ID,
/// stack-address entropy, and a strictly monotonic `AtomicU64` counter mixed via SplitMix64.
fn generate_uuid_v4() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    static ORIGIN: OnceLock<Instant> = OnceLock::new();

    let origin = *ORIGIN.get_or_init(Instant::now);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = u64::from(std::process::id());

    let sys_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let sys_lo = sys_nanos as u64;
    let sys_hi = (sys_nanos >> 64) as u64;

    let mono_nanos = origin.elapsed().as_nanos() as u64;
    let stack_entropy = (&seq as *const u64 as usize) as u64;

    let seed_a = sys_lo
        ^ mono_nanos.rotate_left(17)
        ^ pid.rotate_left(33)
        ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let seed_b = sys_hi
        ^ mono_nanos.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ stack_entropy.rotate_left(11)
        ^ seq.rotate_left(29)
        ^ 0xA076_1D64_78BD_642F;

    let mut hi = splitmix64(seed_a ^ splitmix64(seed_b));
    let mut lo = splitmix64(seed_b ^ splitmix64(seed_a.wrapping_add(seq)));

    // Set RFC 4122 version 4 (0100) in bits 48..52 of `hi` (i.e. bits 12..16 from LSB).
    hi = (hi & 0xFFFF_FFFF_FFFF_0FFF) | 0x0000_0000_0000_4000;
    // Set RFC 4122 variant 1 (10xx) in the top two bits of `lo`.
    lo = (lo & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;

    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (hi >> 32) as u32,
        ((hi >> 16) & 0xFFFF) as u16,
        (hi & 0xFFFF) as u16,
        (lo >> 48) as u16,
        lo & 0x0000_FFFF_FFFF_FFFF,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier};
    use std::thread;

    #[test]
    fn rejects_blind_action_without_observation_uuid() {
        let guard = ObserveFirstGuard::new();
        assert_eq!(
            guard.verify_and_consume(None, "win-1", 1),
            Err(GuardError::MissingObservation)
        );
        assert_eq!(
            guard.verify_and_consume(Some(""), "win-1", 1),
            Err(GuardError::MissingObservation)
        );
        assert_eq!(
            guard.verify_and_consume(Some("   "), "win-1", 1),
            Err(GuardError::MissingObservation)
        );
    }

    #[test]
    fn accepts_fresh_observation_once_and_rejects_replay() {
        let guard = ObserveFirstGuard::new();
        let token = guard.record_observation("win-1", 7);

        assert_eq!(token.target_id, "win-1");
        assert_eq!(token.version, 7);
        assert_eq!(guard.pending_count(), 1);

        // First consumption succeeds.
        assert_eq!(guard.verify_and_consume(Some(&token.uuid), "win-1", 7), Ok(()));
        assert_eq!(guard.pending_count(), 0);

        // Replay is rejected.
        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-1", 7),
            Err(GuardError::UnknownOrReused)
        );
    }

    #[test]
    fn rejects_expired_observation_after_ttl() {
        let guard = ObserveFirstGuard::with_ttl(Duration::from_millis(20));
        let token = guard.record_observation("win-exp", 1);

        thread::sleep(Duration::from_millis(30));

        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-exp", 1),
            Err(GuardError::Expired)
        );
        // Consumed even on expiry failure.
        assert_eq!(guard.pending_count(), 0);
    }

    #[test]
    fn rejects_version_optimistic_lock_drift() {
        let guard = ObserveFirstGuard::new();
        let token = guard.record_observation("win-ver", 3);

        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-ver", 4),
            Err(GuardError::VersionDrift {
                expected: 3,
                actual: 4
            })
        );
        // Token was consumed on failed verification, so retrying at version 3 also fails.
        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-ver", 3),
            Err(GuardError::UnknownOrReused)
        );
    }

    #[test]
    fn rejects_target_mismatch() {
        let guard = ObserveFirstGuard::new();
        let token = guard.record_observation("win-A", 1);

        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-B", 1),
            Err(GuardError::TargetMismatch {
                expected: "win-A".to_string(),
                actual: "win-B".to_string()
            })
        );
        // Token was consumed on failed verification.
        assert_eq!(
            guard.verify_and_consume(Some(&token.uuid), "win-A", 1),
            Err(GuardError::UnknownOrReused)
        );
    }

    #[test]
    fn concurrent_double_spend_allows_at_most_one_consumer() {
        let guard = Arc::new(ObserveFirstGuard::new());
        let token = guard.record_observation("win-race", 42);
        let thread_count = 8;
        let barrier = Arc::new(Barrier::new(thread_count));

        let mut handles = Vec::with_capacity(thread_count);
        for _ in 0..thread_count {
            let guard = Arc::clone(&guard);
            let barrier = Arc::clone(&barrier);
            let uuid = token.uuid.clone();
            handles.push(thread::spawn(move || {
                barrier.wait();
                guard.verify_and_consume(Some(&uuid), "win-race", 42)
            }));
        }

        let mut ok_count = 0usize;
        let mut reused_count = 0usize;
        for handle in handles {
            match handle.join().expect("worker thread panicked") {
                Ok(()) => ok_count += 1,
                Err(GuardError::UnknownOrReused) => reused_count += 1,
                Err(other) => panic!("unexpected error in concurrent double-spend: {other:?}"),
            }
        }

        assert_eq!(ok_count, 1);
        assert_eq!(reused_count, thread_count - 1);
        assert_eq!(guard.pending_count(), 0);
    }

    #[test]
    fn invalidate_target_and_capacity_bound() {
        let guard = ObserveFirstGuard::new();
        let t_a1 = guard.record_observation("win-A", 1);
        let t_a2 = guard.record_observation("win-A", 2);
        let t_b1 = guard.record_observation("win-B", 1);
        assert_eq!(guard.pending_count(), 3);

        guard.invalidate_target("win-A");
        assert_eq!(guard.pending_count(), 1);
        assert_eq!(
            guard.verify_and_consume(Some(&t_a1.uuid), "win-A", 1),
            Err(GuardError::UnknownOrReused)
        );
        assert_eq!(
            guard.verify_and_consume(Some(&t_a2.uuid), "win-A", 2),
            Err(GuardError::UnknownOrReused)
        );
        assert_eq!(guard.verify_and_consume(Some(&t_b1.uuid), "win-B", 1), Ok(()));

        // Capacity bound: inserting more than MAX_PENDING_OBSERVATIONS evicts the oldest tokens.
        let mut tokens = Vec::with_capacity(MAX_PENDING_OBSERVATIONS + 5);
        for i in 0..(MAX_PENDING_OBSERVATIONS + 5) {
            tokens.push(guard.record_observation("win-cap", i as u64));
        }
        assert_eq!(guard.pending_count(), MAX_PENDING_OBSERVATIONS);

        // The first 5 tokens must have been evicted.
        for (i, evicted) in tokens.iter().take(5).enumerate() {
            assert_eq!(
                guard.verify_and_consume(Some(&evicted.uuid), "win-cap", i as u64),
                Err(GuardError::UnknownOrReused)
            );
        }

        // The newest token must still be valid.
        let last_idx = tokens.len() - 1;
        assert_eq!(
            guard.verify_and_consume(Some(&tokens[last_idx].uuid), "win-cap", last_idx as u64),
            Ok(())
        );

        guard.clear();
        assert_eq!(guard.pending_count(), 0);
    }

    #[test]
    fn uuid_v4_format_uniqueness_and_error_display() {
        let guard = ObserveFirstGuard::new();
        let mut seen = HashSet::new();
        for i in 0..128 {
            let token = guard.record_observation("win-fmt", i);
            let parts: Vec<&str> = token.uuid.split('-').collect();
            assert_eq!(parts.len(), 5);
            assert_eq!(parts[0].len(), 8);
            assert_eq!(parts[1].len(), 4);
            assert_eq!(parts[2].len(), 4);
            assert_eq!(parts[3].len(), 4);
            assert_eq!(parts[4].len(), 12);
            assert!(parts[2].starts_with('4'), "expected UUID v4: {}", token.uuid);
            let variant = parts[3].chars().next().unwrap();
            assert!(
                matches!(variant, '8' | '9' | 'a' | 'b'),
                "expected RFC 4122 variant in {}",
                token.uuid
            );
            assert!(seen.insert(token.uuid));
        }

        let err = GuardError::VersionDrift {
            expected: 3,
            actual: 4,
        };
        let msg = err.to_string();
        assert!(msg.contains("VersionDrift") && msg.contains('3') && msg.contains('4'));
    }
}
