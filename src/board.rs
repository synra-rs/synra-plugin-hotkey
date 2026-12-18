//! Pending requests belong to one open page and one explicitly selected computer.
use crate::{layout::Layout, shortcuts::KEYS};
use synra_plugin_sdk::{
    DeviceTarget, Outcome,
    devices::DesktopPicker,
    host,
    peer_check::PeerCheck,
    views::{ViewEffect, ViewError},
};

mod render;
#[cfg(test)]
mod tests;

pub const EXECUTE: &str = "_plugin.@synra-plugin/hotkey.execute";
const TIMEOUT: u64 = 5000;

// Schedule the review wakeup at send time. A later event invalidates the
// view but cannot install a timer. Five-second buckets share at most two
// extra timers across the nine unacknowledged buttons.
fn review_deadline(initial: u64) -> u64 {
    initial
        .div_ceil(TIMEOUT)
        .saturating_mul(TIMEOUT)
        .saturating_add(35_000)
}

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Waiting {
        id: String,
        until: u64,
        reviewing: bool,
    },
    Finished(&'static str),
}

pub struct Board {
    layout: Layout,
    editing: bool,
    moving: Option<usize>,
    devices: DesktopPicker,
    pub(crate) check: Option<PeerCheck>,
    slots: [Slot; KEYS.len()],
    notice: Option<&'static str>,
}

impl Board {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            editing: false,
            moving: None,
            devices: DesktopPicker::default(),
            check: None,
            slots: Default::default(),
            notice: None,
        }
    }

    fn target(&self) -> Option<&DeviceTarget> {
        self.devices.online()
    }

    fn reset(&mut self) {
        self.devices.deselect();
        self.check = None;
        self.slots = Default::default();
        self.editing = false;
        self.moving = None;
        self.notice = None;
    }

    fn update(&mut self, devices: Vec<DeviceTarget>, now: u64) {
        if self.devices.update(devices) {
            self.reset();
            self.notice = Some("所选电脑已离线或移除，请重新选择");
        }
        if let Some(check) = &mut self.check {
            check.refresh(now);
        }
        for slot in &mut self.slots {
            if matches!(slot,Slot::Waiting{until,..} if *until<=now) {
                *slot = Slot::Finished("未收到执行结果，请先核实对端");
            }
        }
    }

    pub fn read(&mut self) {
        let devices = host::device_list();
        let denied = devices.is_err();
        self.update(devices.unwrap_or_default(), host::env_monotonic_ms());
        if denied {
            self.notice = Some("无法读取设备，请检查设备列表权限");
        }
    }

    fn waiting(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| matches!(slot, Slot::Waiting { .. }))
    }

    fn deadlines(&self) -> Vec<u64> {
        self.slots
            .iter()
            .filter_map(|s| match s {
                Slot::Waiting { until, .. } => Some(*until),
                _ => None,
            })
            .collect()
    }

    fn schedule(&self) -> Vec<u64> {
        let mut times = self.deadlines();
        for slot in &self.slots {
            if let Slot::Waiting {
                until,
                reviewing: false,
                ..
            } = slot
            {
                times.push(review_deadline(*until));
            }
        }
        times.sort_unstable();
        times.dedup();
        times
    }

    pub fn interact(&mut self, node: u32, binding: &str) -> Result<ViewEffect, ViewError> {
        if self.editing {
            self.edit(node, binding)?;
        } else if self.target().is_none() {
            match (node, binding) {
                (10..=15, "select") => {
                    self.devices.select((node - 10) as usize)?;
                    self.notice = None;
                }
                (16, "prev") => self.devices.turn(false)?,
                (17, "next") => self.devices.turn(true)?,
                _ => return Err(ViewError::Rejected),
            }
        } else if (node, binding) == (18, "change") {
            self.reset();
        } else if let Some(check) = &mut self.check {
            if (node, binding) == (25, "back") {
                self.check = None;
            } else {
                let peer = self.devices.online().ok_or(ViewError::Stale)?;
                return check.interact(&peer.id, node, binding);
            }
        } else {
            match (node, binding) {
                (120, "checkSetup") if !self.waiting() => {
                    let target = self.target().ok_or(ViewError::Stale)?;
                    let (check, effect) = PeerCheck::begin(
                        &target.id,
                        "Hotkey",
                        &[("模拟按键", crate::receiver::KEYS)],
                    );
                    self.notice = None;
                    self.check = Some(check);
                    return Ok(effect);
                }
                (20, "edit") if !self.waiting() => {
                    self.editing = true;
                    self.notice = None;
                }
                (100..=108, "send") => {
                    let index = (node - 100) as usize;
                    if !host::env_can("device:send:*") || !host::env_can(crate::events::SUBSCRIBE) {
                        self.notice = Some("需要发送消息和订阅回执权限");
                    } else {
                        self.notice = None;
                        self.send(
                            index,
                            host::env_request_id(),
                            host::env_monotonic_ms(),
                            |peer, body| {
                                matches!(host::device_send(peer, EXECUTE, body), Outcome::Ok(_))
                            },
                        )?;
                    }
                }
                _ => return Err(ViewError::Rejected),
            }
        }
        Ok(ViewEffect::RefreshSchedule(self.schedule()))
    }

    fn edit(&mut self, node: u32, binding: &str) -> Result<(), ViewError> {
        match (node, binding) {
            (21, "done") => {
                self.editing = false;
                self.moving = None;
                if !self.layout.save() {
                    self.notice = Some("布局仅在本页生效，请检查存储权限");
                }
            }
            (33..=35, "columns") => self.layout.columns = (node - 30) as u8,
            (100..=108, "move") => {
                let key = (node - 100) as usize;
                if let Some(first) = self.moving.take() {
                    let position = self
                        .layout
                        .order
                        .iter()
                        .position(|&k| k == key)
                        .ok_or(ViewError::Rejected)?;
                    self.layout.move_key(first, position);
                } else {
                    self.moving = Some(key);
                }
            }
            _ => return Err(ViewError::Rejected),
        }
        Ok(())
    }

    fn send(
        &mut self,
        index: usize,
        id: String,
        now: u64,
        queue: impl FnOnce(&str, &str) -> bool,
    ) -> Result<(), ViewError> {
        let peer = self.target().ok_or(ViewError::Rejected)?.id.clone();
        let slot = self.slots.get_mut(index).ok_or(ViewError::Rejected)?;
        if matches!(slot, Slot::Waiting { .. }) {
            return Err(ViewError::Rejected);
        }
        let payload = serde_json::json!({"requestId":id,"shortcutId":KEYS[index].0}).to_string();
        *slot = Slot::Waiting {
            id,
            until: now.saturating_add(TIMEOUT),
            reviewing: false,
        };
        if !queue(&peer, &payload) {
            *slot = Slot::Finished("发送失败，请检查连接和授权");
        }
        Ok(())
    }

    pub fn receive(
        &mut self,
        from: &str,
        id: &str,
        shortcut: &str,
        result: Option<&'static str>,
        now: u64,
    ) -> bool {
        if self.target().map(|peer| peer.id.as_str()) != Some(from) {
            return false;
        }
        let Some(index) = KEYS.iter().position(|(s, _)| *s == shortcut) else {
            return false;
        };
        let slot = &mut self.slots[index];
        let Slot::Waiting {
            id: current,
            until,
            reviewing,
        } = slot
        else {
            return false;
        };
        if current != id || now >= *until {
            return false;
        }
        if let Some(text) = result {
            *slot = Slot::Finished(text);
        } else if !*reviewing {
            *until = review_deadline(*until);
            *reviewing = true;
        }
        true
    }
}
