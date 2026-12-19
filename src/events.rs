//! Verify the declared peer and sender plugin, then correlate
//! each business response independently of its transport envelope.
use crate::{
    board::{Board, EXECUTE},
    receiver::{Receiver, ResultCode, perform},
};
use serde_json::{Value, json};
use synra_plugin_sdk::{Error, Outcome, host};

const RESPONSE: &str = "_plugin.@synra-plugin/hotkey.response";
pub const SUBSCRIBE: &str = "event:subscribe:_plugin.@synra-plugin/hotkey.*";

fn rejected() -> Outcome {
    Outcome::Err(Error {
        code: "rejected".into(),
        message: "not a current Hotkey event".into(),
        details: None,
    })
}

pub(crate) fn uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
            }
        })
}

enum Reply {
    Review,
    Final(&'static str),
}

struct Message<'a> {
    from: &'a str,
    id: &'a str,
    shortcut: &'a str,
    reply: Option<Reply>,
}

fn decode(value: &Value) -> Option<Message<'_>> {
    let from = value["from"].as_str()?;
    let payload = value["payload"].as_object()?;
    let id = payload.get("requestId")?.as_str()?;
    let shortcut = payload.get("shortcutId")?.as_str()?;
    if value["senderPluginId"] != "@synra-plugin/hotkey"
        || !uuid(from)
        || !uuid(id)
        || !crate::shortcuts::KEYS
            .iter()
            .any(|(name, _)| *name == shortcut)
    {
        return None;
    }
    let reply = match value["event"].as_str()? {
        EXECUTE if payload.len() == 2 => None,
        RESPONSE if payload.len() == 3 => Some(match payload.get("status")?.as_str()? {
            "review" => Reply::Review,
            "sent" => Reply::Final("按键已发送，请核实效果"),
            "declined" => Reply::Final("接收端已拒绝"),
            "expired" => Reply::Final("接收端确认超时"),
            "ok" => Reply::Final("已执行"),
            "denied" => Reply::Final("接收端未授权模拟按键"),
            "unsupported" => Reply::Final("接收端未开放模拟按键"),
            "noTarget" => Reply::Final("请先在电脑上选中目标窗口"),
            "failed" => Reply::Final("未发送按键，请检查窗口焦点、按键占用和应用权限"),
            "busy" => Reply::Final("接收端繁忙"),
            "conflict" => Reply::Final("请求编号冲突"),
            _ => return None,
        }),
        _ => return None,
    };
    Some(Message {
        from,
        id,
        shortcut,
        reply,
    })
}

fn completion(value: &Value, receiver: &mut Receiver, now: u64) -> Option<Outcome> {
    let from = value["from"].as_str()?;
    let ticket = value["requestId"].as_str()?;
    let payload = value["payload"].as_object()?;
    if value.get("senderPluginId").is_some()
        || !uuid(from)
        || !uuid(ticket)
        || payload.len() != 2
        || payload.get("action")? != crate::receiver::KEYS
    {
        return None;
    }
    let result = match payload.get("status")?.as_str()? {
        "completed" => ResultCode::Sent,
        "declined" => ResultCode::Declined,
        "failed" => ResultCode::Failed,
        "expired" => ResultCode::Expired,
        _ => return None,
    };
    let status = result.as_str();
    let (id, shortcut) = receiver.finish(from, ticket, result, now)?;
    Some(respond(from, id, shortcut, status))
}

fn respond(from: &str, id: &str, shortcut: &str, status: &str) -> Outcome {
    let payload = json!({"requestId":id,"shortcutId":shortcut,"status":status});
    host::device_send(from, RESPONSE, &payload.to_string())
}

pub fn deliver(
    raw: &str,
    board: Option<&mut Board>,
    receiver: &mut Receiver,
    platform: &str,
) -> Outcome {
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return rejected();
    };
    if value["event"] == "_synra.device.changed"
        && value.get("senderPluginId").is_none()
        && value["payload"] == json!({})
    {
        return Outcome::Ok(String::new());
    }
    if value["event"] == "_synra.plugin.status.checked" {
        let check = board.and_then(|b| b.check.as_mut());
        return if check.is_some_and(|c| c.receive(&value, host::env_monotonic_ms())) {
            Outcome::Ok(String::new())
        } else {
            rejected()
        };
    }
    if value["event"] == "_synra.action.completed" {
        return completion(&value, receiver, host::env_monotonic_ms()).unwrap_or_else(rejected);
    }
    let Some(Message {
        from,
        id,
        shortcut,
        reply,
    }) = decode(&value)
    else {
        return rejected();
    };
    let now = host::env_monotonic_ms();
    if let Some(reply) = reply {
        let result = match reply {
            Reply::Review => None,
            Reply::Final(text) => Some(text),
        };
        return if board.is_some_and(|b| b.receive(from, id, shortcut, result, now)) {
            Outcome::Ok(String::new())
        } else {
            rejected()
        };
    }
    if host::env_host_kind() != "desktop"
        || !host::env_can(SUBSCRIBE)
        || !host::env_can("device:send:*")
    {
        return rejected();
    }
    let result: ResultCode = receiver.resolve(from, id, shortcut, platform, now, perform);
    respond(from, id, shortcut, result.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_and_payload_are_strict() {
        let id = "11111111-1111-4111-8111-111111111111";
        let mut event = json!({"from":id,"event":EXECUTE,"senderPluginId":"@synra-plugin/hotkey",
            "payload":{"requestId":id,"shortcutId":"copy"}});
        assert!(decode(&event).is_some());
        event["payload"]["platform"] = json!("macos");
        assert!(decode(&event).is_none());
        event["event"] = json!(RESPONSE);
        event["payload"] = json!({"requestId":id,"shortcutId":"copy","status":"ok"});
        assert!(decode(&event).is_some());
        event["senderPluginId"] = json!("@other/plugin");
        assert!(decode(&event).is_none());
        assert!(!uuid("invalid"));
    }
}
