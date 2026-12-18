use crate::{
    board::Board,
    receiver::{self, Receiver},
};
use std::cell::RefCell;
use synra_plugin_sdk::{
    host,
    views::{
        Interaction, ViewControl, ViewEffect, ViewError, ViewInput, ViewNode as Node, ViewTree,
    },
};

#[cfg(target_arch = "wasm32")]
use {crate::layout::Layout, synra_plugin_sdk::views::ViewContext};

#[derive(Default)]
pub struct Runtime {
    pub platform: String,
    pub receiver: Receiver,
    pub page: Option<Page>,
}

thread_local! {
    pub static STATE: RefCell<Runtime> = RefCell::default();
}

pub struct Page {
    id: u64,
    revision: u64,
    pub board: Option<Board>,
}

impl Page {
    pub fn interact(&mut self, event: Interaction) -> Result<ViewEffect, ViewError> {
        if self.id != event.id || event.request <= self.revision {
            return Err(ViewError::Stale);
        }
        if !matches!(event.input, ViewInput::Press) {
            return Err(ViewError::Rejected);
        }
        self.revision = event.request;
        self.board
            .as_mut()
            .ok_or(ViewError::Rejected)?
            .interact(event.node, &event.binding)
    }

    fn tree(&mut self, platform: &str) -> ViewTree {
        let mut nodes = if let Some(board) = &mut self.board {
            board.read();
            board.render()
        } else {
            let system = match platform {
                "windows" => "Windows",
                "linux" => "Linux",
                "macos" => "macOS",
                _ => "未知平台",
            };
            let available = receiver::supports_keys();
            let keys = available && host::env_can(receiver::KEYS);
            let events = host::env_can(crate::events::SUBSCRIBE) && host::env_can("device:send:*");
            let message = if !available {
                "当前宿主未开放模拟按键"
            } else if !keys {
                "模拟按键未授权"
            } else if !events {
                "需要消息订阅和回执发送权限"
            } else {
                "已允许执行内置快捷键。请先切到目标窗口，收到请求后回首页逐次核对。"
            };
            vec![
                Node::status(2, format!("接收端 · {system}")),
                Node::text(3, message),
                Node::text(
                    4,
                    if events {
                        "已允许接收请求和发送回执"
                    } else {
                        "接收请求或发送回执的权限未开启"
                    },
                ),
                Node::text(
                    5,
                    "只接受已配对设备发来的内置快捷键。返回插件详情，停用插件或撤销权限即可停止接收。",
                ),
            ]
        };
        // Every button in a grid is already reachable through its parent.
        let cells = nodes
            .iter()
            .filter_map(|n| match &n.control {
                ViewControl::Grid(grid) => Some(grid.children.as_slice()),
                _ => None,
            })
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        let root = nodes
            .iter()
            .map(|n| n.id)
            .filter(|id| !cells.contains(id))
            .collect::<Vec<_>>();
        nodes.push(Node::column(1, root));
        ViewTree { root: 1, nodes }
    }
}

#[cfg(target_arch = "wasm32")]
impl synra_plugin_sdk::views::Guest for crate::guest::Plugin {
    fn open(context: ViewContext) -> Result<ViewTree, ViewError> {
        STATE.with_borrow_mut(|state| {
            if context.entry != "hotkey" || state.page.is_some() {
                return Err(ViewError::Unavailable);
            }
            let board = match host::env_host_kind().as_str() {
                "desktop" => None,
                "mobile" => Some(Board::new(Layout::load())),
                _ => return Err(ViewError::Unavailable),
            };
            let mut page = Page {
                id: context.id,
                revision: 0,
                board,
            };
            let tree = page.tree(&state.platform);
            state.page = Some(page);
            Ok(tree)
        })
    }
    fn read(id: u64) -> Result<ViewTree, ViewError> {
        STATE.with_borrow_mut(|s| {
            s.page
                .as_mut()
                .filter(|page| page.id == id)
                .map(|page| page.tree(&s.platform))
                .ok_or(ViewError::Stale)
        })
    }
    fn interact(event: Interaction) -> Result<ViewEffect, ViewError> {
        STATE.with_borrow_mut(|s| s.page.as_mut().ok_or(ViewError::Stale)?.interact(event))
    }
    fn close(id: u64) {
        STATE.with_borrow_mut(|s| {
            if s.page.as_ref().is_some_and(|p| p.id == id) {
                s.page = None;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_generation_and_interaction_sequence_precede_dispatch() {
        let mut page = Page {
            id: 8,
            revision: 0,
            board: None,
        };
        let press = |id, request| Interaction {
            id,
            request,
            node: 10,
            binding: "select".into(),
            input: ViewInput::Press,
        };
        assert!(matches!(page.interact(press(7, 5)), Err(ViewError::Stale)));
        assert_eq!(page.revision, 0);
        // Even a rejected interaction consumes its sequence number.
        assert!(matches!(
            page.interact(press(8, 1)),
            Err(ViewError::Rejected)
        ));
        assert!(matches!(page.interact(press(8, 1)), Err(ViewError::Stale)));
    }
}
