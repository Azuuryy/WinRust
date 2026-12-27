//! Card drag in Task View. A drop never activates or closes the window.
use super::*;
use catalog::Window;

pub(in crate::switcher) const DONE: u32 = WM_APP + 155;

#[derive(Clone, Copy)]
struct Press { win: Window, x: i32, y: i32, dragging: bool }

thread_local! {
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
    static TARGET: Cell<Option<Action>> = const { Cell::new(None) };
    static LOST: Cell<bool> = const { Cell::new(false) };
    static GENERATION: Cell<usize> = const { Cell::new(0) };
}

pub(in crate::switcher) fn active() -> bool { PRESS.get().is_some_and(|p| p.dragging) }
pub(super) fn target() -> Option<Action> { TARGET.get() }

pub(super) fn clear() {
    GENERATION.set(GENERATION.get().wrapping_add(1));
    LOST.set(false);
    TARGET.set(None);
    if PRESS.take().is_some() { unsafe { release_capture(); } }
}

unsafe fn release_capture() {
    if GetCapture() == SWWND.get() { ReleaseCapture(); }
    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
}

pub(in crate::switcher) fn lost() {
    if PRESS.take().is_some() {
        LOST.set(true);
        TARGET.set(None);
        unsafe { InvalidateRect(SWWND.get(), null(), 0); }
    }
}

pub(in crate::switcher) unsafe fn begin(k: Option<usize>, x: i32, y: i32) {
    LOST.set(false);
    if !ROW.with_borrow(|r| r.as_ref().is_some_and(|r| r.native_actions)) { return; }
    let Some(win) = SW.with_borrow(|(v, _)| k.and_then(|i| v.get(i)).copied().and_then(catalog::lookup)) else { return };
    PRESS.set(Some(Press { win, x, y, dragging: false }));
    SetCapture(SWWND.get());
}

fn destination(row: &Row, src: [u8; 16], x: i32, y: i32) -> Option<usize> {
    let Action::Go(i) = row.hit(x,y)? else { return None };
    (row.ids[i] != src).then_some(i)
}

fn crossed(dx: i32, dy: i32, cx: i32, cy: i32) -> bool {
    dx.abs() >= cx.max(1) || dy.abs() >= cy.max(1)
}

pub(in crate::switcher) unsafe fn moved(x: i32, y: i32) -> bool {
    let Some(mut p) = PRESS.get() else { return false };
    let start = !p.dragging;
    if start {
        if !crossed(x-p.x, y-p.y, GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) { return false; }
        p.dragging = true;
        PRESS.set(Some(p));
        switcher_hover::cancel(SWWND.get());
        SW_ON_X.set(false);
        ROW.with_borrow_mut(|r| if let Some(r) = r { r.hover = None; });
    }
    let dest = ROW.with_borrow(|r| destination(r.as_ref()?, p.win.desktop, x, y)).map(Action::Go);
    SetCursor(LoadCursorW(null_mut(), if dest.is_some() { IDC_HAND } else { IDC_SIZEALL }));
    if TARGET.replace(dest) != dest || start { InvalidateRect(SWWND.get(), null(), 0); }
    true
}

pub(in crate::switcher) unsafe fn page(back: bool) {
    ROW.with_borrow_mut(|r| if let Some(r) = r {
        if back { r.first = r.first.saturating_sub(r.slots); }
        else if r.first + r.slots < r.ids.len() { r.first += r.slots; }
    });
    TARGET.set(None);
    preview::refresh();
    InvalidateRect(SWWND.get(), null(), 0);
}

pub(in crate::switcher) unsafe fn release(x: i32, y: i32) -> bool {
    if LOST.take() { return true; }
    let Some(p) = PRESS.take() else { return false };
    release_capture();
    if !p.dragging { return false; }
    let sw = SWWND.get() as usize;
    TARGET.set(None);
    InvalidateRect(sw as HWND, null(), 0);
    let win = p.win;
    let to = ROW.with_borrow(|r| {
        let row = r.as_ref()?;
        destination(row, win.desktop, x, y).map(|i| row.ids[i])
    });
    let Some(to) = to else { return true };
    if ORIGIN.get() == win.raw as HWND { ORIGIN.set(null_mut()); }
    let generation = GENERATION.get();
    shared::spawn(move || {
        let ok = native::move_window(win.raw as HWND, win.pid, win.desktop, to).is_some();
        PostMessageW(sw as HWND, DONE, generation, ok as isize);
    });
    true
}

pub(in crate::switcher) unsafe fn done(generation: usize, success: isize) {
    if generation != GENERATION.get() || !super::active() { return; }
    if success == 0 { windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING); }
    catalog::reload();
}

#[test]
fn drag_threshold_and_valid_target_only() {
    assert!(!crossed(2,-3,4,4));
    assert!(crossed(-4,1,4,4));
    let mut row = Row::new(vec![[1;16],[2;16]], 0);
    row.native_actions = true;
    row.arrange(sc(600), sc(200), sc(600), false);
    let r = row.buttons[1].0;
    let (x,y) = (r.left+sc(10), r.bottom-sc(10));
    assert_eq!(destination(&row, [1;16], x, y), Some(1));
    assert_eq!(destination(&row, [2;16], x, y), None);
    assert_eq!(destination(&row, [1;16], -1, -1), None);
    let close = row.close_rect(1).unwrap();
    assert_eq!(destination(&row, [1;16], close.left, close.top), None);
}
