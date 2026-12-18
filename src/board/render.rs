use super::*;
use synra_plugin_sdk::views::ViewNode as Node;

fn label(name: &str) -> String {
    name.chars().filter(|c|!c.is_control() && !matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).take(16).collect()
}

impl Board {
    pub fn render(&self) -> Vec<Node> {
        let mut nodes = Vec::new();
        if let Some(message) = self.notice {
            nodes.push(Node::text(2, message));
        }
        let Some(target) = self.target() else {
            nodes.push(Node::text(
                3,
                if self.devices.is_empty() {
                    "没有已配对的电脑"
                } else {
                    "选择要控制的电脑"
                },
            ));
            for (i, peer) in self.devices.visible().iter().enumerate() {
                let suffix = peer.id.get(28..).unwrap_or_default();
                let state = if peer.online { "在线" } else { "离线" };
                nodes.push(Node::button(
                    10 + i as u32,
                    format!("{} · {suffix} · {state}", label(&peer.name)),
                    "select",
                    peer.online,
                ));
            }
            if self.devices.can_turn(false) {
                nodes.push(Node::button(16, "上一页", "prev", true));
            }
            if self.devices.can_turn(true) {
                nodes.push(Node::button(17, "下一页", "next", true));
            }
            return nodes;
        };
        nodes.push(Node::status(
            4,
            format!(
                "目标电脑 · {} · {}",
                label(&target.name),
                target.id.get(28..).unwrap_or_default()
            ),
        ));
        if self.editing {
            nodes.push(Node::button(21, "保存布局", "done", true));
            nodes.push(Node::text(
                22,
                if self.moving.is_some() {
                    "选择放置位置，再点原位置可取消"
                } else {
                    "选择要移动的快捷键"
                },
            ));
            nodes.push(Node::grid(32, 3, [33, 34, 35]));
            for n in 3..=5u8 {
                nodes.push(Node::button(
                    30 + u32::from(n),
                    format!("{n} 列"),
                    "columns",
                    n != self.layout.columns,
                ));
            }
        } else {
            nodes.push(Node::button(18, "更换电脑", "change", true));
            if let Some(check) = &self.check {
                check.render(&mut nodes);
                return nodes;
            }
            nodes.push(Node::button(20, "编辑布局", "edit", !self.waiting()));
        }
        let ids: Vec<_> = self.layout.order.iter().map(|&i| 100 + i as u32).collect();
        nodes.push(Node::grid(5, self.layout.columns, ids));
        for &i in &self.layout.order {
            let waiting = matches!(self.slots[i], Slot::Waiting { .. });
            let title = KEYS[i].1;
            let name = if self.moving == Some(i) {
                format!("✓ {title}")
            } else if waiting {
                format!("{title}…")
            } else {
                title.to_owned()
            };
            nodes.push(Node::button(
                100 + i as u32,
                name,
                if self.editing { "move" } else { "send" },
                !waiting,
            ));
        }
        if !self.editing {
            if !self.waiting() {
                nodes.push(PeerCheck::entry());
            }
            for (i, slot) in self.slots.iter().enumerate() {
                let detail = match slot {
                    Slot::Idle => continue,
                    Slot::Waiting {
                        reviewing: true, ..
                    } => "请在电脑首页确认",
                    Slot::Waiting { .. } => "等待对端回执",
                    Slot::Finished(text) => text,
                };
                nodes.push(Node::text(
                    200 + i as u32,
                    format!("{} · {} · {detail}", label(&target.name), KEYS[i].1),
                ));
            }
        }
        nodes
    }
}
