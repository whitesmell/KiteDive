#![allow(dead_code)]

use std::sync::{Arc, Mutex, Once, OnceLock};

pub type KeyReleaser = Arc<dyn Fn(&[InputKey]) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputKey {
    Command,
    Shift,
    Option,
    Control,
    MouseLeft,
    MouseRight,
}

impl InputKey {
    pub fn as_str(self) -> &'static str {
        match self {
            InputKey::Command => "command",
            InputKey::Shift => "shift",
            InputKey::Option => "option",
            InputKey::Control => "control",
            InputKey::MouseLeft => "mouse_left",
            InputKey::MouseRight => "mouse_right",
        }
    }
}

pub struct InputLedger {
    held: Mutex<Vec<InputKey>>,
    releaser: KeyReleaser,
}

pub struct KeyHoldGuard<'a> {
    ledger: &'a InputLedger,
    key: InputKey,
}

impl KeyHoldGuard<'_> {
    pub fn key(&self) -> InputKey {
        self.key
    }
}

impl Drop for KeyHoldGuard<'_> {
    fn drop(&mut self) {
        let _ = self.ledger.release(self.key);
    }
}

impl InputLedger {
    pub fn with_releaser(releaser: impl Fn(&[InputKey]) + Send + Sync + 'static) -> Self {
        Self {
            held: Mutex::new(Vec::new()),
            releaser: Arc::new(releaser),
        }
    }

    pub fn press(&self, key: InputKey) {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if !held.contains(&key) {
            held.push(key);
        }
    }

    pub fn release(&self, key: InputKey) -> bool {
        let removed = {
            let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = held.iter().position(|&k| k == key) {
                held.remove(pos);
                true
            } else {
                false
            }
        };
        if removed {
            (self.releaser)(&[key]);
        }
        removed
    }

    pub fn hold_guard(&self, key: InputKey) -> KeyHoldGuard<'_> {
        self.press(key);
        KeyHoldGuard { ledger: self, key }
    }

    pub fn held_keys(&self) -> Vec<InputKey> {
        self.held.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn release_all(&self) -> Vec<InputKey> {
        let mut drained = {
            let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *held)
        };
        if drained.is_empty() {
            return drained;
        }
        drained.reverse();
        (self.releaser)(&drained);
        drained
    }
}

impl Drop for InputLedger {
    fn drop(&mut self) {
        let _ = self.release_all();
    }
}

fn global_releaser_slot() -> &'static Mutex<Option<KeyReleaser>> {
    static SLOT: OnceLock<Mutex<Option<KeyReleaser>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

pub fn set_global_releaser(releaser: impl Fn(&[InputKey]) + Send + Sync + 'static) {
    let mut slot = global_releaser_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *slot = Some(Arc::new(releaser));
}

pub fn global_ledger() -> &'static InputLedger {
    static LEDGER: OnceLock<InputLedger> = OnceLock::new();
    LEDGER.get_or_init(|| {
        InputLedger::with_releaser(|keys| {
            let cb = {
                let slot = global_releaser_slot()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                slot.clone()
            };
            if let Some(releaser) = cb {
                releaser(keys);
            }
        })
    })
}

pub fn release_all_global() -> Vec<InputKey> {
    global_ledger().release_all()
}

pub fn install_panic_release_hook() {
    static HOOK_ONCE: Once = Once::new();
    HOOK_ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = release_all_global();
            }));
            prev(info);
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn recording_ledger() -> (InputLedger, Arc<Mutex<Vec<Vec<InputKey>>>>) {
        let calls: Arc<Mutex<Vec<Vec<InputKey>>>> = Arc::new(Mutex::new(Vec::new()));
        let calls_clone = Arc::clone(&calls);
        let ledger = InputLedger::with_releaser(move |keys| {
            calls_clone
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(keys.to_vec());
        });
        (ledger, calls)
    }

    #[test]
    fn press_release_and_idempotent_release_all() {
        assert_eq!(InputKey::Command.as_str(), "command");
        assert_eq!(InputKey::Shift.as_str(), "shift");
        assert_eq!(InputKey::Option.as_str(), "option");
        assert_eq!(InputKey::Control.as_str(), "control");
        assert_eq!(InputKey::MouseLeft.as_str(), "mouse_left");
        assert_eq!(InputKey::MouseRight.as_str(), "mouse_right");

        let (ledger, calls) = recording_ledger();
        ledger.press(InputKey::Command);
        ledger.press(InputKey::Command); // duplicate ignored
        ledger.press(InputKey::Shift);
        assert_eq!(ledger.held_keys(), vec![InputKey::Command, InputKey::Shift]);

        assert!(ledger.release(InputKey::Command));
        assert!(!ledger.release(InputKey::Command)); // already released
        assert_eq!(ledger.held_keys(), vec![InputKey::Shift]);

        let first = ledger.release_all();
        assert_eq!(first, vec![InputKey::Shift]);
        assert!(ledger.held_keys().is_empty());

        let second = ledger.release_all();
        assert!(second.is_empty());

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(recorded, vec![vec![InputKey::Command], vec![InputKey::Shift]]);
    }

    #[test]
    fn release_all_uses_lifo_order() {
        let (ledger, calls) = recording_ledger();
        ledger.press(InputKey::Control);
        ledger.press(InputKey::Option);
        ledger.press(InputKey::Shift);
        ledger.press(InputKey::Command);
        ledger.press(InputKey::MouseLeft);

        let drained = ledger.release_all();
        let expected = vec![
            InputKey::MouseLeft,
            InputKey::Command,
            InputKey::Shift,
            InputKey::Option,
            InputKey::Control,
        ];
        assert_eq!(drained, expected);
        assert!(ledger.held_keys().is_empty());
        assert_eq!(*calls.lock().unwrap(), vec![expected]);
    }

    #[test]
    fn raii_hold_guard_releases_on_normal_drop_and_panic_unwind() {
        let (ledger, calls) = recording_ledger();

        {
            let guard = ledger.hold_guard(InputKey::Command);
            assert_eq!(guard.key(), InputKey::Command);
            assert_eq!(ledger.held_keys(), vec![InputKey::Command]);
        }
        assert!(ledger.held_keys().is_empty());

        let res = catch_unwind(AssertUnwindSafe(|| {
            let _g1 = ledger.hold_guard(InputKey::Shift);
            let _g2 = ledger.hold_guard(InputKey::MouseRight);
            assert_eq!(
                ledger.held_keys(),
                vec![InputKey::Shift, InputKey::MouseRight]
            );
            panic!("simulated crash while holding keys");
        }));
        assert!(res.is_err());
        assert!(ledger.held_keys().is_empty());

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                vec![InputKey::Command],
                vec![InputKey::MouseRight],
                vec![InputKey::Shift],
            ]
        );
    }

    #[test]
    fn ledger_drop_releases_remaining_held_keys() {
        let calls: Arc<Mutex<Vec<Vec<InputKey>>>> = Arc::new(Mutex::new(Vec::new()));
        let calls_clone = Arc::clone(&calls);

        {
            let ledger = InputLedger::with_releaser(move |keys| {
                calls_clone
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(keys.to_vec());
            });
            ledger.press(InputKey::Option);
            ledger.press(InputKey::MouseLeft);
        }

        let recorded = calls.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![vec![InputKey::MouseLeft, InputKey::Option]]
        );
    }

    #[test]
    fn poisoned_mutex_still_releases_held_keys() {
        let (ledger, calls) = recording_ledger();

        let res = catch_unwind(AssertUnwindSafe(|| {
            let mut guard = ledger.held.lock().unwrap();
            guard.push(InputKey::Command);
            guard.push(InputKey::Shift);
            panic!("poison held mutex");
        }));
        assert!(res.is_err());
        assert!(ledger.held.is_poisoned());

        let drained = ledger.release_all();
        assert_eq!(drained, vec![InputKey::Shift, InputKey::Command]);
        assert!(ledger.held_keys().is_empty());
        assert_eq!(
            *calls.lock().unwrap(),
            vec![vec![InputKey::Shift, InputKey::Command]]
        );
    }
}
