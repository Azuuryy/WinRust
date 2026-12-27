//! Run actions off the bar thread. A successful SendInput is not a successful desktop switch.
use super::*;
use std::time::{Duration, Instant};
use std::sync::atomic::AtomicU64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Action { Go(usize), New, Close(usize), Prev, Next }

static REQUEST: AtomicU64 = AtomicU64::new(0);
static SERIAL: Mutex<()> = Mutex::new(());
type Id = [u8; 16];

fn valid(a: Action, n: usize) -> bool {
    match a {
        Action::Go(i) => i < n,
        Action::New => n > 0,
        Action::Close(i) => n > 1 && i < n,
        _ => false,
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

fn pause() { thread::sleep(Duration::from_millis(25)); }

fn current(ids: &[Id]) -> Option<usize> {
    let (now, index) = desktop_snapshot()?;
    (now == ids).then_some(index)
}

struct Request { token: u64, ids: Vec<Id>, origin: usize }

impl Request {
    fn live(&self) -> bool { REQUEST.load(Relaxed) == self.token }

    fn key(&self, index: usize, key: u16) -> bool {
        for _ in 0..60 {
            if !self.live() { return false; }
            if modifiers_free() { return current(&self.ids) == Some(index) && send(key); }
            pause();
        }
        false
    }

    fn go(&self, target: usize) -> bool {
        let start = Instant::now();
        let mut retries = 0;
        while self.live() && start.elapsed() < Duration::from_secs(5) {
            let Some(from) = current(&self.ids) else { break };
            if from == target { return true; }
            let expected = match unsafe { native::apply(Action::Go(target), &self.ids, from) } {
                Some(true) => target,
                _ => {
                    let right = target > from;
                    if !self.key(from, if right { VK_RIGHT } else { VK_LEFT }) { break; }
                    if right { from + 1 } else { from - 1 }
                }
            };
            let mut settled = 0;
            for _ in 0..36 {
                pause();
                if !self.live() { return false; }
                match current(&self.ids) {
                    Some(i) if i == expected => settled += 1,
                    Some(i) if i == from => settled = 0,
                    _ => return false,
                }
                if settled == 10 { break; }
            }
            if settled == 10 {
                if expected == target { return true; }
            } else {
                // Retry a rejected or bouncing switch once. Never replay a close or create.
                if retries != 0 || current(&self.ids) != Some(from) { break; }
                retries += 1;
            }
        }
        false
    }

    fn perform(&self, a: Action) -> bool {
        if !self.live() || !valid(a, self.ids.len()) { return false; }
        if let Action::Go(target) = a { return self.go(target); }
        if current(&self.ids) != Some(self.origin) { return false; }
        match unsafe { native::apply(a, &self.ids, self.origin) } {
            Some(false) => return false,
            Some(true) => {}
            None => match a {
                Action::New => return self.key(self.origin, b'D' as u16),
                Action::Close(i) if i == self.origin => return self.key(i, VK_F4),
                // Never close by keystroke on behalf of an inactive desktop.
                _ => return false,
            }
        }
        for _ in 0..48 {
            pause();
            if !self.live() { return false; }
            if let Some((now, _)) = desktop_snapshot() {
                match a {
                    Action::Close(i) if !now.contains(&self.ids[i]) => return true,
                    Action::New if now.len() > self.ids.len() => return true,
                    _ => {}
                }
            }
        }
        false
    }
}

pub(super) fn cancel() { REQUEST.fetch_add(1, Relaxed); }

pub(super) fn run(a: Action, ids: Vec<Id>, origin: usize) {
    let req = Request { token: REQUEST.fetch_add(1, Relaxed).wrapping_add(1), ids, origin };
    shared::spawn(move || {
        let Ok(_lock) = SERIAL.lock() else { return };
        if !req.perform(a) && req.live() {
            liquid::note("desktop action did not settle");
            unsafe { windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING); }
        }
    });
}

#[test]
fn action_bounds() {
    assert!(!valid(Action::Close(0), 1));
    assert!(valid(Action::Close(1), 2));
    assert!(valid(Action::Close(0), 2));
    assert!(!valid(Action::Close(2), 2));
    assert!(!valid(Action::Go(2), 2));
    assert!(valid(Action::Go(0), 2));
    assert!(valid(Action::New, 1));
}
