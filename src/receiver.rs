//! Bounded business-level replay window, independent of transport request IDs.
use crate::shortcuts::chord_for;
use std::collections::VecDeque;
use synra_plugin_sdk::{Outcome, host};

const CAPACITY: usize = 256;
const WINDOW_MS: u64 = 60_000;
pub const KEYS: &str = "platform:simulate-keys";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultCode {
    Done,
    Denied,
    Unsupported,
    Failed,
    Busy,
    Conflict,
}
impl ResultCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "ok",
            Self::Denied => "denied",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
            Self::Busy => "busy",
            Self::Conflict => "conflict",
        }
    }
}

struct Record {
    from: String,
    id: String,
    shortcut: String,
    expires: u64,
    result: ResultCode,
}

#[derive(Default)]
pub struct Receiver {
    seen: VecDeque<Record>,
}

pub fn supports_keys() -> bool {
    host::platform_capabilities().iter().any(|cap| cap == KEYS)
}

pub fn perform(chord: &str) -> ResultCode {
    if !supports_keys() {
        return ResultCode::Unsupported;
    }
    if !host::env_can(KEYS) {
        return ResultCode::Denied;
    }
    match host::platform_simulate_keys(chord) {
        Outcome::Ok(_) => ResultCode::Done,
        Outcome::Err(e) if matches!(e.code.as_str(), "capabilityDenied" | "capability_denied") => {
            ResultCode::Denied
        }
        Outcome::Err(_) => ResultCode::Failed,
    }
}

impl Receiver {
    pub fn resolve(
        &mut self,
        from: &str,
        id: &str,
        shortcut: &str,
        platform: &str,
        now: u64,
        run: impl FnOnce(&str) -> ResultCode,
    ) -> ResultCode {
        while self.seen.front().is_some_and(|r| r.expires <= now) {
            self.seen.pop_front();
        }
        if let Some(r) = self.seen.iter().find(|r| r.id == id && r.from == from) {
            return if r.shortcut == shortcut {
                r.result
            } else {
                ResultCode::Conflict
            };
        }
        if self.seen.len() >= CAPACITY {
            return ResultCode::Busy;
        }
        let Some(chord) = chord_for(shortcut, platform) else {
            return ResultCode::Unsupported;
        };
        let result = run(chord);
        self.seen.push_back(Record {
            from: from.into(),
            id: id.into(),
            shortcut: shortcut.into(),
            expires: now.saturating_add(WINDOW_MS),
            result,
        });
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_returns_the_recorded_decision_without_a_second_effect() {
        let mut receiver = Receiver::default();
        let calls = std::cell::Cell::new(0);
        let run = |chord: &str| {
            assert_eq!(chord, "Meta+C");
            calls.set(calls.get() + 1);
            ResultCode::Done
        };
        for _ in 0..3 {
            assert_eq!(
                receiver.resolve("peer", "id", "copy", "macos", 10, run),
                ResultCode::Done
            );
        }
        assert_eq!(
            receiver.resolve("peer", "id", "paste", "macos", 11, run),
            ResultCode::Conflict
        );
        assert_eq!(
            receiver.resolve("peer", "x", "Ctrl+X", "macos", 11, run),
            ResultCode::Unsupported
        );
        assert_eq!(calls.get(), 1);
    }
    #[test]
    fn saturation_cannot_evict_a_recent_request() {
        let mut receiver = Receiver::default();
        let send = |r: &mut Receiver, id: &str, now| {
            r.resolve("peer", id, "copy", "windows", now, |_| ResultCode::Denied)
        };
        for i in 0..CAPACITY {
            assert_eq!(send(&mut receiver, &i.to_string(), 10), ResultCode::Denied);
        }
        assert_eq!(send(&mut receiver, "new", 11), ResultCode::Busy);
        assert_eq!(
            send(&mut receiver, "new", 10 + WINDOW_MS),
            ResultCode::Denied
        );
    }
}
