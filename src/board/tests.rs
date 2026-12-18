use super::*;
use synra_plugin_sdk::{DeviceKind, DevicePlatform};

fn device(id: &str, online: bool) -> DeviceTarget {
    DeviceTarget {
        id: id.into(),
        name: "Office".into(),
        kind: DeviceKind::Desktop,
        platform: DevicePlatform::Desktop,
        online,
    }
}

fn selected() -> Board {
    let mut board = Board::new(Layout::parse("{}"));
    board.update(vec![device("computer", true)], 0);
    assert!(board.interact(10, "select").is_ok());
    board
}

#[test]
fn independent_slots_accept_only_matching_current_replies() {
    let mut board = selected();
    assert!(
        board
            .send(0, "a".into(), 0, |peer, payload| {
                assert_eq!(peer, "computer");
                assert_eq!(payload, r#"{"requestId":"a","shortcutId":"copy"}"#);
                true
            })
            .is_ok()
    );
    assert!(board.send(0, "b".into(), 1, |_, _| unreachable!()).is_err());
    assert!(board.send(2, "c".into(), 200, |_, _| true).is_ok());
    assert_eq!(board.deadlines(), [TIMEOUT, TIMEOUT + 200]);
    assert!(board.interact(20, "edit").is_err());
    assert!(board.interact(120, "checkSetup").is_err());
    assert!(!board.render().iter().any(|n| n.id == 120));
    assert!(!board.receive("other", "a", "copy", Some("ok"), 300));
    assert!(!board.receive("computer", "c", "copy", Some("ok"), 300));
    assert!(board.receive("computer", "c", "paste", Some("ok"), 300));
    assert!(!board.receive("computer", "c", "paste", Some("ok"), 301));
    assert_eq!(board.deadlines(), [TIMEOUT]);
    assert!(board.receive("computer", "a", "copy", Some("ok"), 400));
    assert!(board.deadlines().is_empty());
}

#[test]
fn review_uses_preinstalled_deadlines_and_never_extends_on_replay() {
    let mut board = selected();
    for i in 0..9 {
        assert!(board.send(i, i.to_string(), i as u64, |_, _| true).is_ok());
    }
    assert_eq!(board.schedule().len(), 11);
    let end = review_deadline(TIMEOUT);
    assert!(board.schedule().contains(&end));
    assert!(board.receive("computer", "0", "copy", None, 100));
    board.update(vec![device("computer", true)], TIMEOUT + 9);
    assert!(board.receive("computer", "0", "copy", None, end - 1));
    assert_eq!(board.schedule(), [end]);
    assert!(!board.receive("computer", "0", "copy", Some("sent"), end));
    board.update(vec![device("computer", true)], end);
    assert!(board.schedule().is_empty());
}

#[test]
fn failed_send_and_late_reply_do_not_roll_back_a_retry() {
    let mut board = selected();
    assert!(board.send(0, "a".into(), 0, |_, _| false).is_ok());
    assert!(board.deadlines().is_empty());
    assert!(board.send(0, "b".into(), 0, |_, _| true).is_ok());
    assert!(!board.receive("computer", "b", "copy", Some("ok"), TIMEOUT));
    board.update(vec![device("computer", true)], TIMEOUT);
    assert!(matches!(board.slots[0], Slot::Finished(_)));
    assert!(board.send(0, "c".into(), TIMEOUT, |_, _| true).is_ok());
    assert!(!board.receive("computer", "b", "copy", Some("ok"), TIMEOUT + 1));
    assert_eq!(board.deadlines(), [TIMEOUT * 2]);
}

#[test]
fn reorder_does_not_retarget_and_disconnect_requires_new_selection() {
    let mut board = selected();
    board.update(vec![device("other", true), device("computer", true)], 1);
    assert!(
        board
            .send(0, "a".into(), 1, |peer, _| peer == "computer")
            .is_ok()
    );
    assert_eq!(board.deadlines(), [TIMEOUT + 1]);
    board.update(vec![device("other", true), device("computer", false)], 2);
    assert!(board.deadlines().is_empty());
    assert!(board.target().is_none());
    assert!(board.interact(11, "select").is_err());
    assert!(board.interact(10, "select").is_ok());
    assert!(!board.receive("computer", "a", "copy", Some("ok"), 3));
    board.update(vec![], 4);
    assert!(board.target().is_none());
}

#[test]
fn pagination_and_edit_mode_never_trigger_a_send() {
    let mut board = Board::new(Layout::parse("{}"));
    board.update((0..8).map(|n| device(&n.to_string(), true)).collect(), 0);
    assert!(board.interact(17, "next").is_ok());
    assert!(board.interact(12, "select").is_err());
    assert!(board.interact(11, "select").is_ok());
    assert_eq!(board.target().map(|peer| peer.id.as_str()), Some("7"));
    assert!(board.interact(20, "edit").is_ok());
    assert!(board.interact(100, "send").is_err());
    assert!(board.interact(35, "columns").is_ok());
    assert!(board.interact(100, "move").is_ok());
    assert!(board.interact(103, "move").is_ok());
    assert_eq!(board.layout.columns, 5);
    assert_eq!(board.layout.order[3], 0);
    assert!(board.deadlines().is_empty());
}
