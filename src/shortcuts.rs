//! IDs are stable even when the grid is reordered.
pub const KEYS: [(&str, &str); 9] = [
    ("copy", "复制"),
    ("cut", "剪切"),
    ("paste", "粘贴"),
    ("undo", "撤销"),
    ("redo", "重做"),
    ("select-all", "全选"),
    ("save", "保存"),
    ("find", "查找"),
    ("open-folder", "打开文件夹"),
];

/// Return the only platform-specific chord that can be emitted for a built-in shortcut id.
pub fn chord_for(shortcut_id: &str, platform: &str) -> Option<&'static str> {
    Some(match platform {
        // The host maps Meta to the native Windows, Super or Command modifier.
        "windows" | "desktop" | "linux" => match shortcut_id {
            "copy" => "Ctrl+C",
            "cut" => "Ctrl+X",
            "paste" => "Ctrl+V",
            "undo" => "Ctrl+Z",
            "redo" => "Ctrl+Y",
            "select-all" => "Ctrl+A",
            "save" => "Ctrl+S",
            "find" => "Ctrl+F",
            "open-folder" => "Meta+E",
            _ => return None,
        },
        "macos" => match shortcut_id {
            "copy" => "Meta+C",
            "cut" => "Meta+X",
            "paste" => "Meta+V",
            "undo" => "Meta+Z",
            "redo" => "Meta+Shift+Z",
            "select-all" => "Meta+A",
            "save" => "Meta+S",
            "find" => "Meta+F",
            "open-folder" => "Meta+Shift+G",
            _ => return None,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::chord_for;

    #[test]
    fn built_in_shortcuts_have_fixed_chords() {
        assert_eq!(chord_for("copy", "windows"), Some("Ctrl+C"));
        assert_eq!(chord_for("paste", "linux"), Some("Ctrl+V"));
        assert_eq!(chord_for("copy", "desktop"), Some("Ctrl+C"));
        assert_eq!(chord_for("open-folder", "desktop"), Some("Meta+E"));
        assert_eq!(chord_for("open-folder", "linux"), Some("Meta+E"));
        assert_eq!(chord_for("copy", "macos"), Some("Meta+C"));
        assert_eq!(chord_for("redo", "macos"), Some("Meta+Shift+Z"));
    }

    #[test]
    fn unknown_shortcuts_are_refused() {
        assert_eq!(chord_for("ctrl-alt-delete", "windows"), None);
    }
}
