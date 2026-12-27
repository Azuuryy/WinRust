//! Run one Windows desktop shortcut at a time after the picker releases focus.
use super::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Action { Go(usize), New, Close, Prev, Next }

static BUSY: AtomicBool = AtomicBool::new(false);

fn shortcut(a: Action, current: usize, n: usize) -> Option<u16> {
    match a {
        Action::Go(i) if i < n && i != current => Some(if i > current { VK_RIGHT } else { VK_LEFT }),
        Action::New => Some(b'D' as u16),
        Action::Close if n > 1 => Some(VK_F4),
        _ => None,
    }
}

fn modifiers_free() -> bool {
    [VK_CONTROL, VK_LWIN, VK_RWIN, VK_MENU, VK_SHIFT].iter().all(|&vk| unsafe { GetAsyncKeyState(vk as i32) >= 0 })
}

fn send(key: u16) -> bool {
    let down = |v| key_input(v, 0, 0);
    let up = |v| key_input(v, KEYEVENTF_KEYUP, 0);
    let seq = [down(VK_LWIN), down(VK_CONTROL), down(key), up(key), up(VK_CONTROL), up(VK_LWIN)];
    unsafe { SendInput(seq.len() as u32, seq.as_ptr(), size_of::<INPUT>() as i32) == seq.len() as u32 }
}

pub(super) fn run(a: Action, ids: Vec<[u8; 16]>, mut current: usize) {
    if shortcut(a, current, ids.len()).is_none() { return; }
    shared::spawn_one(&BUSY, move || {
        // Never release a physical modifier the user is still holding.
        for _ in 0..40 {
            if modifiers_free() { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        let start = std::time::Instant::now();
        while let Some(key) = shortcut(a, current, ids.len()) {
            // A stale picker must never close or select a different desktop.
            let Some((now, index)) = desktop_snapshot() else { return };
            if now != ids || index != current || !modifiers_free() || !send(key) { return; }
            let Action::Go(target) = a else { return };
            current = if target > current { current + 1 } else { current - 1 };
            if current == target { return; }
            // Don't queue more arrows until the previous transition is visible.
            for _ in 0..40 {
                std::thread::sleep(Duration::from_millis(20));
                if start.elapsed() > Duration::from_secs(3) { return; }
                if desktop_snapshot().is_some_and(|(v, i)| v == ids && i == current) { break; }
            }
        }
    });
}

#[test]
fn shortcuts_respect_bounds_and_the_last_desktop() {
    assert_eq!(shortcut(Action::Go(2), 0, 3), Some(VK_RIGHT));
    assert_eq!(shortcut(Action::Go(0), 2, 3), Some(VK_LEFT));
    assert_eq!(shortcut(Action::Go(2), 2, 3), None);
    assert_eq!(shortcut(Action::Go(3), 0, 3), None);
    assert_eq!(shortcut(Action::Close, 0, 1), None);
    assert_eq!(shortcut(Action::Close, 0, 2), Some(VK_F4));
    assert_eq!(shortcut(Action::New, 0, 1), Some(b'D' as u16));
}
