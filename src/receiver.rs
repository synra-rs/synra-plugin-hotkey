//! Bounded business-level replay window, independent of transport request IDs.
use crate::shortcuts::chord_for;
use std::collections::VecDeque;
use synra_plugin_sdk::{Outcome, host};

const CAPACITY: usize = 256;
const WINDOW_MS: u64 = 60_000;
pub const KEYS: &str = "platform:simulate-keys";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultCode {
    Pending(String),
    Sent,
    Declined,
    Expired,
    Done,
    Denied,
    Unsupported,
    Failed,
    NoTarget,
    Busy,
    Conflict,
}
impl ResultCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending(_) => "review",
            Self::Sent => "sent",
            Self::Declined => "declined",
            Self::Expired => "expired",
            Self::Done => "ok",
            Self::Denied => "denied",
            Self::Unsupported => "unsupported",
            Self::Failed => "failed",
            Self::NoTarget => "noTarget",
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
        Outcome::Ok(body) => admission(&body),
        Outcome::Err(e) if e.code == "unavailable" => ResultCode::NoTarget,
        Outcome::Err(e) if e.code == "busy" => ResultCode::Busy,
        Outcome::Err(e) if matches!(e.code.as_str(), "capabilityDenied" | "capability_denied") => {
            ResultCode::Denied
        }
        Outcome::Err(_) => ResultCode::Failed,
    }
}

fn admission(body: &str) -> ResultCode {
    // Core serializes the loopback recorder's successful unit return as null.
    if body == "null" {
        return ResultCode::Done;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return ResultCode::Failed;
    };
    match value["approval"].as_str() {
        Some(id) if crate::events::uuid(id) => ResultCode::Pending(id.into()),
        _ => ResultCode::Failed,
    }
}

impl Receiver {
    pub fn finish(
        &mut self,
        from: &str,
        ticket: &str,
        result: ResultCode,
        now: u64,
    ) -> Option<(&str, &str)> {
        let entry = self.seen.iter_mut().find(|r| {
            r.from == from
                && r.expires > now
                && matches!(&r.result, ResultCode::Pending(id) if id == ticket)
        })?;
        entry.result = result;
        Some((&entry.id, &entry.shortcut))
    }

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
                r.result.clone()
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
            result: result.clone(),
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
    fn review_binds_one_ticket_to_one_peer_and_caches_only_the_final_status() {
        let mut receiver = Receiver::default();
        let ticket = "11111111-1111-4111-8111-111111111111";
        let body = serde_json::json!({"approval":ticket}).to_string();
        assert_eq!(admission("null"), ResultCode::Done);
        for input in ["", "{}", "ok", r#"{"approval":"bad"}"#] {
            assert_eq!(admission(input), ResultCode::Failed);
        }
        let start = receiver.resolve("peer", "id", "save", "windows", 0, |_| admission(&body));
        assert_eq!(start, ResultCode::Pending(ticket.into()));
        let replay = |r: &mut Receiver| {
            r.resolve("peer", "id", "save", "windows", 5, |_| ResultCode::Conflict)
        };
        assert_eq!(replay(&mut receiver), start);
        for (peer, id, time) in [
            ("other", ticket, 1),
            ("peer", "bad", 2),
            ("peer", ticket, WINDOW_MS),
        ] {
            assert!(receiver.finish(peer, id, ResultCode::Sent, time).is_none());
        }
        assert_eq!(
            receiver.finish("peer", ticket, ResultCode::Declined, 4),
            Some(("id", "save"))
        );
        assert!(
            receiver
                .finish("peer", ticket, ResultCode::Sent, 5)
                .is_none()
        );
        assert_eq!(replay(&mut receiver), ResultCode::Declined);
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
