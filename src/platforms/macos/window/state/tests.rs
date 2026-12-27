use super::*;
use Action::{Draw, DrawAgain, End, Open, Send, Shown, Size, StopInput};

const SEEN: Now = Now {
    at: 100.0,
    visible: true,
    asleep: false,
    locked: false,
    key: true,
    refresh: 1.0 / 60.0,
};
const LOCKED: Now = Now {
    visible: false,
    locked: true,
    ..SEEN
};
const SIZE: [i32; 2] = [600, 800];
const CLOSED: i64 = i64::MIN | 9 << 32;

fn at(at: f64) -> Now {
    Now { at, ..SEEN }
}

fn image(number: i64) -> Event {
    Event::Image {
        number,
        size: SIZE,
        shared: true,
    }
}

fn gpu(number: i64) -> Event {
    Event::Gpu {
        number,
        success: true,
    }
}

fn display(number: i64, at: f64) -> Event {
    Event::Display { number, at }
}

fn drawn(number: i64) -> Event {
    Event::Drawn { number, done: true }
}

/// The whole way of a frame that the screen took at once.
fn show(state: &mut State, number: i64, now: Now) -> Vec<Action> {
    let mut out = state.step(image(number), now);
    for event in [drawn(number), gpu(number), display(number, now.at)] {
        out.extend(state.step(event, now));
    }
    out
}

/// A window with its first frame on the screen.
fn opened() -> State {
    let mut state = State::new(Some([2000, 1300]), false, 99.0);
    let out = show(&mut state, 1, SEEN);
    let shown = Shown {
        number: 1,
        at: 100.0,
    };
    assert_eq!(out, [Size(SIZE), Open, Draw(1), Send(1), shown]);
    state
}

/// A window whose first frame found no screen.
fn unseen(now: Now) -> State {
    let mut state = State::new(None, false, now.at);
    state.step(image(1), now);
    for _ in 0..ATTEMPTS {
        for event in [drawn(1), gpu(1), display(1, 0.0)] {
            assert!(!state.step(event, now).contains(&End { well: false }));
        }
        if state.refreshes() {
            assert_eq!(state.step(Event::Refresh, now), [Draw(1)]);
        }
    }
    state
}

fn fails(mut state: State, event: Event) -> bool {
    let out = state.step(event, SEEN);
    let ended = out.last() == Some(&End { well: false });
    assert!(
        !ended || state.step(Event::Close, SEEN).is_empty(),
        "after the end"
    );
    ended
}

#[test]
fn a_receipt_needs_the_gpu_and_the_display_in_any_order() {
    let mut state = opened();
    assert_eq!(state.step(image(2), at(100.1)), [Draw(2)]);
    state.step(drawn(2), at(100.1));
    assert_eq!(state.step(display(2, 100.1), at(100.1)), []);
    let out = state.step(gpu(2), at(100.2));
    let shown = Shown {
        number: 2,
        at: 100.1,
    };
    assert_eq!(out, [Send(FRAME | 2), Send(2), shown]);
    for event in [
        image(1),
        image(0),
        image(FRAME),
        gpu(1),
        gpu(9),
        display(1, 100.0),
        Event::Again { at: 100.0 },
        Event::Ended,
        Event::Broken,
    ] {
        assert!(fails(opened(), event));
    }
    let mut state = opened();
    state.step(image(2), SEEN);
    state.step(drawn(2), SEEN);
    state.step(gpu(2), SEEN);
    assert!(fails(state, gpu(2)), "the same notice twice");
    let mut state = opened();
    state.step(image(2), SEEN);
    let failed = Event::Gpu {
        number: 2,
        success: false,
    };
    assert!(fails(state, failed));
}

#[test]
fn a_frame_follows_only_what_the_gpu_already_read() {
    let mut state = opened();
    state.step(image(2), at(100.1));
    assert!(fails(state, image(3)), "2 is still read");

    let mut state = opened();
    state.step(image(2), at(100.095));
    state.step(drawn(2), at(100.095));
    assert_eq!(state.step(gpu(2), at(100.096)), [Send(FRAME | 2)]);
    // Two drawings in one refresh would hide the first.
    assert_eq!(state.step(image(3), at(100.096)), []);
    let due = state.deadline().unwrap();
    assert!(due > 100.096 && due < 100.096 + SEEN.refresh);
    assert_eq!(state.step(Event::Tick, at(100.0961)), []);
    assert_eq!(state.step(Event::Tick, at(due)), [Draw(3)]);
    state.step(drawn(3), at(due));
    assert_eq!(state.step(gpu(3), at(due)), [Send(FRAME | 3)]);
    assert_eq!(state.step(image(4), at(due)), [], "it waits for a drawable");
    // The later one never answers before.
    assert_eq!(state.step(display(3, due), at(due)), []);
    let out = state.step(display(2, 100.11), at(100.2));
    let sent: Vec<_> = (out.iter())
        .filter(|a| matches!(a, Send(_) | Draw(_)))
        .collect();
    assert_eq!(sent, [&Send(2), &Draw(4), &Send(3)]);

    let mut state = opened();
    state.step(image(2), at(100.1));
    state.step(drawn(2), at(100.1));
    state.step(gpu(2), at(100.1));
    let other = Event::Image {
        number: 3,
        size: [700, 800],
        shared: true,
    };
    assert!(fails(state, other), "another size waits for a quiet window");
}

#[test]
fn a_frame_the_screen_went_past_is_answered_before_the_next() {
    let mut state = opened();
    state.step(image(2), at(100.1));
    state.step(drawn(2), at(100.1));
    state.step(gpu(2), at(100.1));
    assert_eq!(state.step(display(2, 0.0), at(100.12)), []);
    assert!(state.refreshes());
    assert_eq!(state.step(image(3), at(100.12)), [Draw(3)]);
    assert!(!state.refreshes(), "nobody misses the first one");
    state.step(drawn(3), at(100.12));
    state.step(gpu(3), at(100.13));
    let out = state.step(display(3, 100.13), at(100.13));
    assert_eq!(out[..2], [Send(2), Send(3)]);
}

#[test]
fn only_a_drop_in_sight_spends_the_attempts() {
    let drop = |state: &mut State, now: Now| {
        for event in [drawn(2), gpu(2)] {
            state.step(event, now);
        }
        state.step(display(2, 0.0), now)
    };
    let mut state = opened();
    state.step(image(2), SEEN);
    for left in (1..ATTEMPTS).rev() {
        assert_eq!(drop(&mut state, SEEN), []);
        assert!(state.refreshes());
        assert_eq!(state.step(Event::Refresh, SEEN), [Draw(2)], "{left} left");
    }
    assert_eq!(drop(&mut state, SEEN), [End { well: false }]);

    // A drawable that did not come counts the same.
    let mut state = opened();
    state.step(image(2), SEEN);
    let missing = || Event::Drawn {
        number: 2,
        done: false,
    };
    for _ in 1..ATTEMPTS {
        assert_eq!(state.step(missing(), SEEN), []);
        assert_eq!(state.step(Event::Refresh, SEEN), [Draw(2)]);
    }
    assert_eq!(state.step(missing(), SEEN), [End { well: false }]);

    let asleep = Now {
        asleep: true,
        ..SEEN
    };
    let mut state = opened();
    state.step(image(2), asleep);
    for _ in 0..3 * ATTEMPTS {
        assert_eq!(drop(&mut state, asleep), []);
        state.step(Event::Refresh, asleep);
    }

    let mut state = opened();
    state.step(image(2), LOCKED);
    drop(&mut state, LOCKED);
    assert!(!state.refreshes(), "a covered window waits");
    assert_eq!(state.step(Event::Sight, LOCKED), []);
    state.step(Event::Sight, SEEN);
    assert_eq!(state.step(Event::Refresh, SEEN), [Draw(2)]);
}

#[test]
fn a_window_that_showed_nothing_closes_as_soon_as_nobody_can_see_it() {
    let gone = [StopInput, Send(i64::MIN | 12 << 32 | 1)];
    let mut state = unseen(LOCKED);
    assert_eq!(state.step(Event::Close, LOCKED), gone);
    assert_eq!(state.step(Event::Close, LOCKED), [], "asked once");
    assert_eq!(state.step(Event::Ended, LOCKED), [End { well: true }]);

    // The other way round: the user closes, and then the screen locks.
    let mut state = State::new(None, false, 100.0);
    state.step(image(1), SEEN);
    assert_eq!(state.step(Event::Close, SEEN), []);
    state.step(drawn(1), LOCKED);
    state.step(gpu(1), LOCKED);
    assert_eq!(state.step(display(1, 0.0), LOCKED), gone);

    // In sight it waits for the receipt, which it needs to close as usual.
    let mut state = State::new(None, false, 100.0);
    state.step(image(1), SEEN);
    state.step(Event::Close, SEEN);
    state.step(drawn(1), SEEN);
    state.step(gpu(1), SEEN);
    let out = state.step(display(1, 100.0), SEEN);
    assert_eq!(out[0], Send(1));
    assert_eq!(out[2..], [StopInput, Send(CLOSED)]);
    // The Core never came back.
    assert_eq!(state.step(Event::Tick, at(111.9)), []);
    assert_eq!(state.step(Event::Tick, at(112.0)), [End { well: false }]);
}

/// Two frames with the GPU and a third that has no drawable yet.
fn crowded() -> State {
    let mut state = opened();
    for number in 2..=3 {
        state.step(image(number), at(101.0));
        state.step(drawn(number), at(101.0));
        state.step(gpu(number), at(101.0));
    }
    assert_eq!(state.step(image(4), at(101.0)), []);
    state
}

#[test]
fn a_fourth_frame_has_no_place() {
    let mut state = crowded();
    // Even if the GPU were done with the one before it.
    state.announced = Some(4);
    assert!(fails(state, image(5)));
}

#[test]
fn a_frame_without_a_drawable_is_not_drawn_for_a_core_that_left() {
    let mut state = crowded();
    state.step(Event::Close, at(101.0));
    assert_eq!(state.step(Event::Ended, at(101.0)), []);
    let shown = |number| Shown { number, at: 101.0 };
    assert_eq!(state.step(display(2, 101.0), at(101.0)), [shown(2)]);
    let out = state.step(display(3, 101.0), at(101.0));
    assert_eq!(out, [shown(3), End { well: true }]);
}

#[test]
fn a_display_that_came_back_may_drop_a_little_longer() {
    let mut state = opened();
    state.step(image(2), SEEN);
    let dropped = |state: &mut State, now: Now| {
        for event in [drawn(2), gpu(2)] {
            state.step(event, now);
        }
        state.step(display(2, 0.0), now)
    };
    dropped(&mut state, SEEN);
    state.step(Event::Refresh, at(110.0));
    for _ in 0..3 * ATTEMPTS {
        assert_eq!(dropped(&mut state, at(111.9)), []);
        state.step(Event::Refresh, at(111.9));
    }
    for _ in 2..ATTEMPTS {
        assert_eq!(dropped(&mut state, at(112.0)), []);
        state.step(Event::Refresh, at(112.0));
    }
    assert_eq!(dropped(&mut state, at(112.0)), [End { well: false }]);
}

#[test]
fn a_covered_window_returns_its_frame_by_name() {
    for (now, returned) in [
        (LOCKED, true),
        (
            Now {
                asleep: true,
                ..SEEN
            },
            true,
        ),
        (SEEN, false),
    ] {
        let mut state = opened();
        state.step(image(2), now);
        state.step(drawn(2), now);
        state.step(gpu(2), now);
        state.step(display(2, 0.0), now);
        let out = state.step(Event::Close, now);
        assert_eq!(out[..2], [StopInput, Send(CLOSED)]);
        let covered = [Send(i64::MIN | 10 << 32 | 2)];
        assert_eq!(out[2..], covered[..usize::from(returned)]);
    }
}

#[test]
fn a_core_that_leaves_waits_for_the_frame_in_the_gpu() {
    let mut state = opened();
    state.step(image(2), at(100.1));
    state.step(drawn(2), at(100.1));
    state.step(Event::Close, at(100.1));
    assert_eq!(state.step(gpu(2), at(100.1)), [], "nothing more is offered");
    assert_eq!(state.step(Event::Ended, at(100.1)), []);
    assert!(!state.reads());
    let shown = Shown {
        number: 2,
        at: 100.12,
    };
    let out = state.step(display(2, 100.12), at(100.12));
    assert_eq!(out, [shown, End { well: true }], "no receipt");
    assert_eq!(state.deadline(), None);
}

#[test]
fn the_first_frame_has_a_minute_that_a_dark_screen_does_not_spend() {
    let mut state = State::new(None, false, 100.0);
    assert_eq!(state.deadline(), Some(160.0));
    let locked = Now {
        at: 160.0,
        ..LOCKED
    };
    assert_eq!(state.step(Event::Tick, locked), []);
    assert_eq!(state.deadline(), Some(220.0));
    assert_eq!(state.step(Event::Tick, at(219.9)), []);
    assert_eq!(state.step(Event::Tick, at(220.0)), [End { well: false }]);
    // Who asked to close waits for nobody.
    let mut state = State::new(None, false, 100.0);
    assert_eq!(state.step(Event::Close, LOCKED), []);
    assert_eq!(state.step(Event::Tick, locked), [End { well: false }]);
}

#[test]
fn panels_come_in_order_over_the_base_on_the_screen() {
    let modal = |serial: i64, base_frame, base, content| {
        Event::Panel(Panel {
            number: PANEL | FRAME | serial,
            modal: Some(Modal { base_frame, base }),
            content,
        })
    };
    let overlay = |slot: i64, serial: i64, content| {
        Event::Panel(Panel {
            number: PANEL | slot << 56 | serial,
            modal: None,
            content,
        })
    };
    let answer = |state: &mut State, number| {
        for event in [drawn(number), gpu(number), display(number, 100.0)] {
            state.step(event, SEEN);
        }
    };
    let mut state = opened();
    let first = PANEL | FRAME | 1;
    let out = state.step(modal(1, 1, true, Content::Image), SEEN);
    assert_eq!(out, [Draw(first)]);
    answer(&mut state, first);
    assert_eq!(
        state.step(modal(2, 1, false, Content::Pose), SEEN),
        [Draw(first + 1)]
    );
    answer(&mut state, first + 1);
    assert_eq!(
        state.step(overlay(6, 3, Content::Image), SEEN),
        [Draw(PANEL | 6 << 56 | 3)]
    );
    answer(&mut state, PANEL | 6 << 56 | 3);
    state.step(modal(4, 1, false, Content::Gone), SEEN);
    answer(&mut state, first + 3);
    // With the dialog gone, frames go ahead again, and not before.
    show(&mut state, 2, SEEN);
    state.step(image(3), SEEN);
    state.step(drawn(3), SEEN);
    state.step(gpu(3), SEEN);
    assert!(!state.step(image(4), SEEN).contains(&End { well: false }));

    assert!(fails(opened(), modal(2, 1, true, Content::Image)), "serial");
    assert!(fails(opened(), modal(1, 7, true, Content::Image)), "base");
    assert!(
        fails(opened(), modal(1, 1, false, Content::Image)),
        "no base"
    );
    assert!(
        fails(opened(), modal(1, 1, true, Content::Pose)),
        "no image"
    );
    assert!(fails(opened(), overlay(7, 1, Content::Image)), "slot");
    assert!(fails(opened(), overlay(1, 1, Content::Pose)), "no image");
    assert!(fails(opened(), overlay(0, 1, Content::Image)), "no dialog");
    let early = State::new(None, false, 99.0);
    assert!(fails(early, overlay(1, 1, Content::Image)), "no base yet");
    let mut busy = opened();
    busy.step(image(2), SEEN);
    assert!(fails(busy, overlay(1, 1, Content::Image)), "a frame waits");
}

#[test]
fn only_the_newest_size_waits_and_half_a_density_is_marked() {
    let fit = |width, half| Event::Fit {
        size: [width, 800],
        half,
    };
    let asks = |width: i64| Send(i64::MIN | 8 << 32 | 800 << 16 | width);
    let mut state = State::new(Some([2000, 1300]), false, 99.0);
    assert_eq!(state.step(fit(700, false), SEEN), [], "nothing is shown");
    let mut state = opened();
    assert_eq!(state.touchable(), Some(SIZE));
    assert_eq!(state.step(fit(700, false), SEEN), [asks(700)]);
    assert_eq!(state.touchable(), None);
    assert_eq!(state.step(fit(710, false), SEEN), []);
    assert_eq!(state.step(fit(720, true), SEEN), []);
    let resized = Event::Image {
        number: 2,
        size: [700, 800],
        shared: true,
    };
    assert_eq!(state.step(resized, SEEN), [Size([700, 800]), Draw(2)]);
    state.step(drawn(2), SEEN);
    state.step(gpu(2), SEEN);
    let out = state.step(display(2, 100.0), SEEN);
    assert_eq!(out.last(), Some(&asks(720 | 0x8000)));
    // Back to the size on the screen: the one asked before must not win.
    let out = state.step(fit(700, false), SEEN);
    assert_eq!(out, []);

    let away = Now { key: false, ..SEEN };
    let mut state = opened();
    assert_eq!(state.step(fit(700, false), away), []);
    for size in [[239, 800], [2001, 800], [600, 1301]] {
        let wrong = Event::Image {
            number: 2,
            size,
            shared: true,
        };
        assert!(fails(opened(), wrong));
    }
}

#[test]
fn an_input_after_a_rest_presents_the_image_again() {
    let mut state = opened();
    assert_eq!(
        state.step(Event::Input(7), at(100.5)),
        [Send(i64::MIN | 7)],
        "it did not rest"
    );
    let out = state.step(Event::Input(7), at(102.0));
    assert_eq!(out, [Send(i64::MIN | 7), DrawAgain]);
    assert_eq!(state.step(Event::Refresh, at(102.01)), [DrawAgain]);
    assert_eq!(state.step(Event::Refresh, at(102.02)), [], "two in the air");
    state.step(Event::Again { at: 0.0 }, at(102.03));
    assert!(state.refreshes());
    state.step(Event::Again { at: 102.03 }, at(102.04));
    assert!(!state.refreshes(), "macOS shows it again");

    let mut state = opened();
    state.step(Event::Input(7), at(102.0));
    state.step(image(2), at(102.0));
    state.step(drawn(2), at(102.0));
    assert_eq!(state.step(gpu(2), at(102.0)), [], "one of them still flies");
    assert_eq!(state.step(Event::Refresh, at(102.0)), []);
    assert!(!state.refreshes(), "the app answered");
    let mut state = opened();
    state.step(Event::Close, SEEN);
    assert_eq!(state.step(Event::Input(7), at(102.0)), []);
}

/// A Core that keeps to its contract, a display that drops what it wants and
/// a user who does anything. Every frame is answered once and in order, and
/// the window always ends well after a close.
#[test]
fn no_order_of_events_breaks_the_contract() {
    let mut unseen = 0;
    for seed in 1..=20_000u64 {
        let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = |sides: u64| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            dice % sides
        };
        let mut now = SEEN;
        let mut state = State::new(Some([2000, 1300]), false, now.at);
        let mut trace = Vec::new();
        // What the Core offered, and what the GPU and the display still owe.
        let (mut offered, mut next, mut read, mut closing) = (Vec::new(), 1, 0, false);
        let (mut submitted, mut again): (Vec<(i64, bool)>, usize) = (Vec::new(), 0);
        let mut ended = None;
        for turn in 0..400 {
            now.at += roll(12) as f64 / 1000.0;
            let done = turn > 300;
            let dark = |now: &Now| !now.visible || now.asleep || now.locked;
            let event = match roll(16) {
                0..=4 if !closing => {
                    let free = offered.is_empty()
                        || offered.len() < FRAMES && offered.last() == Some(&read);
                    if !free {
                        continue;
                    }
                    offered.push(next);
                    next += 1;
                    image(next - 1)
                }
                5..=8 if !submitted.is_empty() => {
                    let at = roll(submitted.len() as u64) as usize;
                    let (number, gpu_done) = submitted[at];
                    // The notices of the display come in order.
                    if gpu_done && at > 0 {
                        continue;
                    }
                    if gpu_done {
                        submitted.remove(at);
                        let shown = !dark(&now) && roll(6) > 0;
                        display(number, if shown { now.at } else { 0.0 })
                    } else {
                        submitted[at].1 = true;
                        gpu(number)
                    }
                }
                9 if again > 0 => {
                    again -= 1;
                    Event::Again { at: now.at }
                }
                10 | 11 if state.refreshes() => Event::Refresh,
                12 if state.deadline().is_some_and(|at| now.at >= at) => Event::Tick,
                13 if !done => {
                    now.visible = roll(3) > 0;
                    now.locked = !now.visible && roll(2) == 0;
                    Event::Sight
                }
                14 => Event::Input(roll(4)),
                15 if done || roll(60) == 0 => Event::Close,
                _ => continue,
            };
            trace.push(format!("{event:?} visible={}", now.visible));
            let mut events = VecDeque::from([event]);
            while let Some(event) = events.pop_front() {
                for action in state.step(event, now) {
                    match action {
                        Draw(number) => {
                            assert!(offered.contains(&number), "{seed}: {trace:#?}");
                            submitted.push((number, false));
                            events.push_back(drawn(number));
                        }
                        DrawAgain => again += 1,
                        Send(message) if message >= FRAME => read = message & !FRAME,
                        Send(message) if message >= 0 => {
                            assert_eq!(offered.first(), Some(&message), "{seed}: {trace:#?}");
                            offered.remove(0);
                        }
                        Send(message) => match message as u64 >> 32 & 255 {
                            9 => closing = true,
                            kind @ (10 | 12) => {
                                assert!(dark(&now), "{seed}: {trace:#?}");
                                assert_eq!(offered.first(), Some(&(message & 0xffff_ffff)));
                                assert_eq!(kind == 12, !closing, "{seed}: {trace:#?}");
                                unseen += u32::from(kind == 12);
                                closing = true;
                                offered.clear();
                            }
                            _ => {}
                        },
                        End { well } => ended = Some(well),
                        _ => {}
                    }
                }
            }
            // The Core leaves when it holds nothing more.
            if closing && offered.is_empty() && ended.is_none() {
                let out = state.step(Event::Ended, now);
                ended = out.iter().find_map(|a| match a {
                    End { well } => Some(*well),
                    _ => None,
                });
                assert!(ended.is_some(), "{seed}: {trace:#?}");
            }
            if ended.is_some() {
                break;
            }
        }
        // Eight drops in sight end the window, and these dice may do that.
        let unlucky = trace.iter().filter(|e| e.contains("at: 0.0")).count() >= ATTEMPTS as usize;
        assert!(ended != Some(false) || unlucky, "{seed}: {trace:#?}");
    }
    assert!(unseen > 100, "{unseen} closed unseen");
}
