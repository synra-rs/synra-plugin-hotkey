//! Native Hotkey panel and the desktop receiver.

use synra_plugin_sdk::{Error, Outcome, exports};

use crate::page::STATE;

pub(crate) struct Plugin;

impl exports::synra::plugin::lifecycle::Guest for Plugin {
    fn activate(config_json: String) -> Outcome {
        let config: serde_json::Value = serde_json::from_str(&config_json).unwrap_or_default();
        STATE.with_borrow_mut(|s| {
            *s = Default::default();
            s.platform = config["platform"].as_str().unwrap_or_default().to_owned();
        });
        Outcome::Ok(String::new())
    }

    fn deactivate() {
        STATE.with_borrow_mut(|s| *s = Default::default());
    }

    fn migrate(_from_version: String, _to_version: String) -> Outcome {
        Outcome::Ok(String::new())
    }

    fn on_tick(_tick_json: String) -> Outcome {
        Outcome::Ok(String::new())
    }

    fn on_event(event_json: String) -> Outcome {
        STATE.with_borrow_mut(|s| {
            crate::events::deliver(
                &event_json,
                s.page.as_mut().and_then(|p| p.board.as_mut()),
                &mut s.receiver,
                &s.platform,
            )
        })
    }
}

impl exports::synra::plugin::share::Guest for Plugin {
    fn can_handle(_item_json: String) -> String {
        r#"{"handled":false}"#.to_owned()
    }

    fn execute(_action: String, _args_json: String) -> Outcome {
        refused()
    }
}

impl exports::synra::plugin::actions::Guest for Plugin {
    fn invoke(_: String, _: String) -> Outcome {
        refused()
    }
}

fn refused() -> Outcome {
    Outcome::Err(Error {
        code: "actionNotFound".to_owned(),
        message: "Hotkey only accepts native view interactions".to_owned(),
        details: None,
    })
}

synra_plugin_sdk::export!(Plugin, views);
