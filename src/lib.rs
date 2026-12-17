//! Native Hotkey panel and receiver.
#![forbid(unsafe_code)]
#![cfg(any(target_arch = "wasm32", test))]
#![cfg_attr(test, allow(dead_code))]

mod board;
mod events;
#[cfg(target_arch = "wasm32")]
mod guest;
mod layout;
mod page;
mod receiver;
mod shortcuts;
