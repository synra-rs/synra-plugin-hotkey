//! Pending requests belong to one open page and one explicitly selected computer.
use crate::{layout::Layout, shortcuts::KEYS};
use synra_plugin_sdk::{
    DeviceKind, DeviceTarget, Outcome, host,
    views::{ViewEffect, ViewError},
};

mod render;
#[cfg(test)]
mod tests;

pub const EXECUTE: &str = "_plugin.@synra-plugin/hotkey.execute";
const PAGE: usize = 6;
const TIMEOUT: u64 = 5000;

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Waiting {
        id: String,
        until: u64,
    },
    Finished(&'static str),
}

pub struct Board {
    layout: Layout,
    editing: bool,
    moving: Option<usize>,
    devices: Vec<DeviceTarget>,
    offset: usize,
    selected: Option<String>,
    slots: [Slot; KEYS.len()],
    notice: Option<&'static str>,
}

impl Board {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            editing: false,
            moving: None,
            devices: vec![],
            offset: 0,
            selected: None,
            slots: Default::default(),
            notice: None,
        }
    }

    fn target(&self) -> Option<&DeviceTarget> {
        let id = self.selected.as_ref()?;
        self.devices.iter().find(|p| p.online && &p.id == id)
    }

    fn reset(&mut self) {
        self.selected = None;
        self.slots = Default::default();
        self.editing = false;
        self.moving = None;
        self.notice = None;
    }

    fn update(&mut self, devices: Vec<DeviceTarget>, now: u64) {
        self.devices = devices
            .into_iter()
            .filter(|p| matches!(p.kind, DeviceKind::Desktop))
            .collect();
        if self.offset >= self.devices.len() {
            self.offset = 0;
        }
        if self.selected.is_some() && self.target().is_none() {
            self.reset();
            self.notice = Some("所选电脑已离线或移除，请重新选择");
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

    fn deadlines(&self) -> Vec<u64> {
        self.slots
            .iter()
            .filter_map(|s| match s {
                Slot::Waiting { until, .. } => Some(*until),
                _ => None,
            })
            .collect()
    }

    pub fn interact(&mut self, node: u32, binding: &str) -> Result<ViewEffect, ViewError> {
        if self.editing {
            self.edit(node, binding)?;
        } else if self.target().is_none() {
            match (node, binding) {
                (10..=15, "select") => {
                    let target = self
                        .devices
                        .get(self.offset + (node - 10) as usize)
                        .filter(|p| p.online)
                        .ok_or(ViewError::Rejected)?;
                    self.selected = Some(target.id.clone());
                    self.notice = None;
                }
                (16, "prev") if self.offset >= PAGE => self.offset -= PAGE,
                (17, "next") if self.offset + PAGE < self.devices.len() => self.offset += PAGE,
                _ => return Err(ViewError::Rejected),
            }
        } else {
            match (node, binding) {
                (18, "change") => self.reset(),
                (20, "edit") if self.deadlines().is_empty() => {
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
        Ok(ViewEffect::RefreshSchedule(self.deadlines()))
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
        result: &'static str,
        now: u64,
    ) -> bool {
        if self.selected.as_deref() != Some(from) {
            return false;
        }
        let Some(index) = KEYS.iter().position(|(s, _)| *s == shortcut) else {
            return false;
        };
        let slot = &mut self.slots[index];
        if !matches!(slot, Slot::Waiting{id:current,until} if current==id && now<*until) {
            return false;
        }
        *slot = Slot::Finished(result);
        true
    }
}
