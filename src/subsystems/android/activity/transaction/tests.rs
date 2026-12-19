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
