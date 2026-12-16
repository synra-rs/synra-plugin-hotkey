use serde_json::Value;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use synra_plugin_sdk::{Outcome, host};

use super::validation::request_id;
use super::{EVENT_RESPONSE, log_info};

const MAX_RESPONSES: usize = 64;
const READY: &str = "_plugin.@synra-plugin/hotkey.ready";

struct Request {
    id: String,
    target: String,
    result: Option<Value>,
}

#[derive(Default)]
struct Inbox(VecDeque<Request>);

impl Inbox {
    fn track(&mut self, id: &str, target: &str) {
        if self.0.len() == MAX_RESPONSES {
            self.0.pop_front();
        }
        self.0.push_back(Request {
            id: id.to_owned(),
            target: target.to_owned(),
            result: None,
        });
    }

    fn receive(&mut self, id: &str, from: &str, payload: &serde_json::Map<String, Value>) -> bool {
        let Some(entry) = self.0.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        if entry.target != from || entry.result.is_some() {
            return false;
        }
        let mut result = serde_json::json!({"requestId": id, "status": payload["status"]});
        for (key, limit) in [("code", 64), ("message", 512)] {
            if let Some(text) = payload.get(key).and_then(Value::as_str) {
                result[key] = Value::String(text.chars().take(limit).collect());
            }
        }
        entry.result = Some(result);
        true
    }

    fn take(&mut self, id: &str) -> Option<Value> {
        let index = self
            .0
            .iter()
            .position(|r| r.id == id && r.result.is_some())?;
        self.0.remove(index)?.result
    }
}

fn inbox() -> MutexGuard<'static, Inbox> {
    static RESPONSES: Mutex<Inbox> = Mutex::new(Inbox(VecDeque::new()));
    RESPONSES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn track(id: &str, target: &str) {
    inbox().track(id, target);
}

pub(super) fn receive(id: &str, from: &str, payload: &serde_json::Map<String, Value>) -> Outcome {
    let accepted = inbox().receive(id, from, payload);
    if accepted {
        // The page reads the checked result. A forged or early notification has no authority.
        let notice = serde_json::json!({ "requestId": id });
        if let Outcome::Err(error) = host::event_emit(READY, &notice.to_string()) {
            log_info(format!(
                "hotkey notification failed requestId={id} code={}",
                error.code
            ));
        }
    }
    Outcome::Ok(String::new())
}

pub(super) fn take(value: &serde_json::Map<String, Value>) -> Outcome {
    let request_id = match request_id(value) {
        Ok(value) => value,
        Err(error) => return error,
    };
    let result = inbox().take(request_id);
    Outcome::Ok(result.unwrap_or(Value::Null).to_string())
}

pub(super) fn reply(from: &str, request_id: &str, outcome: Outcome) -> Outcome {
    let payload = match outcome {
        Outcome::Ok(_) => serde_json::json!({ "requestId": request_id, "status": "ok" }),
        Outcome::Err(error) => serde_json::json!({
            "requestId": request_id,
            "status": "error",
            "code": error.code,
            "message": error.message,
        }),
    };
    let status = payload
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    log_info(format!(
        "hotkey response sending requestId={request_id} status={status} target={from}"
    ));
    match host::device_send(from, EVENT_RESPONSE, &payload.to_string()) {
        Outcome::Ok(_) => {
            log_info(format!(
                "hotkey response sent requestId={request_id} status={status} target={from}"
            ));
            Outcome::Ok(String::new())
        }
        Outcome::Err(error) => {
            log_info(format!(
                "hotkey response send failed requestId={request_id} code={} message={}",
                error.code, error.message
            ));
            Outcome::Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Inbox, MAX_RESPONSES};
    use serde_json::json;

    #[test]
    fn replies_must_match_the_target_and_can_only_be_consumed_once() {
        let mut inbox = Inbox::default();
        inbox.track("copy", "desktop");
        let payload = json!({"requestId":"copy","status":"ok"});
        let Some(data) = payload.as_object() else {
            unreachable!()
        };
        assert!(!inbox.receive("copy", "other", data));
        assert!(!inbox.receive("unknown", "desktop", data));
        assert_eq!(inbox.take("copy"), None);
        assert!(inbox.receive("copy", "desktop", data));
        assert!(!inbox.receive("copy", "desktop", data));
        assert_eq!(inbox.take("copy"), Some(payload));
        assert_eq!(inbox.take("copy"), None);
    }

    #[test]
    fn overflow_only_evicts_the_oldest_entry() {
        let mut inbox = Inbox::default();
        for id in 0..=MAX_RESPONSES {
            inbox.track(&id.to_string(), "desktop");
        }
        assert_eq!(inbox.0.len(), MAX_RESPONSES);
        assert_eq!(inbox.0.front().map(|r| r.id.as_str()), Some("1"));
    }
}
