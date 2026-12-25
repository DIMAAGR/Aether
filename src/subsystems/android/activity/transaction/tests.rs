use super::*;
use crate::subsystems::android::activity::tests::{captured, masked};

#[test]
fn the_captured_transactions_are_rewritten_byte_for_byte() {
    let requests = captured(super::super::bind::DESCRIPTOR, SCHEDULE_TRANSACTION);
    assert_eq!(requests.len(), 4);
    let mut classes = Vec::new();
    for (request, objects) in &requests {
        let items = read_schedule(request).unwrap();
        classes.push(items.iter().map(Item::class).collect::<Vec<_>>().join("+"));
        let (bytes, offsets) = schedule(&items);
        assert_eq!(&offsets, objects);
        assert_eq!(masked(&bytes, &offsets), masked(request, objects));
    }
    assert_eq!(
        classes,
        [
            "LaunchActivityItem+ResumeActivityItem",
            "TopResumedActivityChangeItem",
            "TopResumedActivityChangeItem+PauseActivityItem",
            "DestroyActivityItem",
        ]
    );
}

#[test]
fn the_launch_carries_the_counter_activity() {
    let requests = captured(super::super::bind::DESCRIPTOR, SCHEDULE_TRANSACTION);
    let items = read_schedule(&requests[0].0).unwrap();
    let Item::Launch(launch) = &items[0] else {
        panic!("launch first");
    };
    assert_eq!(
        launch.intent.component,
        Some((
            "dev.aether.probes.counter".into(),
            "dev.aether.visualprobes.CounterActivity".into()
        ))
    );
    assert_eq!(
        launch.intent.categories,
        ["android.intent.category.LAUNCHER"]
    );
    assert_eq!(launch.referrer.as_deref(), Some("com.android.shell"));
    assert_eq!(launch.activity_client_controller, Token::Null);
    assert_eq!(launch.window.task_bounds.bottom, 2400);
}

#[test]
fn empty_activity_result_item_omits_trailing_caller_token() {
    let item = Item::NoResults {
        token: Token::Node(7),
    };
    let (bytes, offsets) = schedule(std::slice::from_ref(&item));
    assert_eq!(read_schedule(&bytes).unwrap(), [item]);
    // Only the item's mActivityToken binder object is present; count=0 ends
    // createTypedArrayList(ResultInfo.CREATOR) with no trailing 28-byte token.
    assert_eq!(offsets.len(), 1);
    let (_, with_result_offsets) = schedule(&[Item::Result {
        token: Token::Node(7),
        result: ActivityResult {
            who: None,
            request: 1,
            code: 0,
            data: None,
        },
    }]);
    assert_eq!(with_result_offsets.len(), 1);
    // An empty list ends right after the 4-byte zero count, whereas one
    // ResultInfo adds 4 (present) + 4 (who) + 4 (req) + 4 (code) + 4 (data) +
    // 28 (mCallerToken) = 48 bytes.
    let (with_result_bytes, _) = schedule(&[Item::Result {
        token: Token::Node(7),
        result: ActivityResult {
            who: None,
            request: 1,
            code: 0,
            data: None,
        },
    }]);
    assert_eq!(with_result_bytes.len() - bytes.len(), 48);
}
