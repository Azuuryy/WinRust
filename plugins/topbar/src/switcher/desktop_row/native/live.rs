//! Interactive integration check. Only the test window and newly created desktop are disposable.
use super::*;

unsafe fn wait(ms: usize, mut ready: impl FnMut() -> bool) -> bool {
    for _ in 0..ms / 20 {
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if ready() { return true; }
        thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

unsafe fn picker(to: [u8;16]) -> Option<LPARAM> {
    open();
    ROW.with_borrow_mut(|r| {
        let row = r.as_mut()?;
        let i = row.ids.iter().position(|id| *id == to)?;
        row.focus = Some(i);
        row.arrange(900, 600, 860, false);
        row.focus = None;
        let rect = row.buttons.iter().find(|(_,a)| row.resolve(*a) == Some(Action::Go(i)))?.0;
        Some(((rect.left + rect.right) / 2) as isize | (((rect.bottom - 40) as isize) << 16))
    })
}

unsafe fn scenario(w: HWND, sw: HWND, initial: [u8;16], temp: [u8;16]) -> Option<()> {
    let point = 100 | (100 << 16);
    let click = |msg, xy| { sw_proc(sw, msg, 0, xy); };
    let card = || SW_CARDS.set((vec![RECT {left:20,top:20,right:260,bottom:200}], vec![None]));
    let at = |guid| desktop_snapshot().is_some_and(|(ids,i)| ids[i] == guid);
    let stable = |guid| {
        wait(3500, || at(guid)) && !wait(950, || !at(guid)) && active_id() == Some(guid)
    };
    if !wait(2500, || window_id(w) == Some(initial) && desktop_snapshot().is_some_and(|(ids,_)| ids.contains(&temp))) { return None; }
    let dest = picker(temp)?;
    catalog::select_all_for_test(false);
    let mut wins = vec![w];
    catalog::populate(&mut wins);
    SW.set((wins,0));
    card();
    click(WM_LBUTTONDOWN, point);
    click(WM_MOUSEMOVE, dest);
    click(WM_LBUTTONUP, dest);
    if !wait(2600, || window_id(w) == Some(temp)) || !at(initial) { return None; }
    println!("drop verified, origin remains active");
    catalog::select_all_for_test(true);
    if !wait(1500, || {
        let mut all = vec![];
        catalog::populate(&mut all);
        all.contains(&w) && catalog::label(w).is_some() && catalog::lookup(w).is_some_and(|e| e.desktop == temp)
    }) { return None; }
    println!("global catalog verified");
    click(WM_LBUTTONDOWN, point);
    click(WM_LBUTTONUP, point);
    if !stable(temp) || GetForegroundWindow() != w { return None; }
    println!("cross-desktop card click and foreground verified");
    let back = picker(initial)?;
    click(WM_LBUTTONDOWN, back);
    click(WM_LBUTTONUP, back);
    if !stable(initial) { return None; }
    println!("desktop click and stable return verified");
    Some(())
}

#[test]
#[ignore = "interactive: creates a single test window and desktop, exercises mouse routing, then cleans up"]
fn live_move_roundtrip() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let _apt = Apartment;
        let (before, start) = desktop_snapshot().unwrap();
        let m = manager().unwrap();
        let initial = find(&m, before[start]).unwrap();
        let window = |ex| CreateWindowExW(ex, wide("STATIC").as_ptr(), wide("WinRust test").as_ptr(),
            WS_OVERLAPPEDWINDOW, 80, 80, 360, 240, null_mut(), null_mut(), null_mut(), null());
        let sw = window(WS_EX_TOOLWINDOW);
        let w = window(WS_EX_APPWINDOW);
        assert!(!w.is_null() && !sw.is_null());
        SWWND.set(sw);
        ShowWindow(w, SW_SHOWNOACTIVATE);
        let mut created = None;
        m.create(&mut created).ok().unwrap();
        let temp = created.unwrap();
        let guid = id(&temp).unwrap();
        assert!(!before.contains(&guid));
        let result = scenario(w, sw, before[start], guid);
        action::cancel();
        clear();
        DestroyWindow(w);
        DestroyWindow(sw);
        if active_id() == Some(guid) { let _ = m.switch_to(initial.as_raw()); }
        wait(2000, || active_id() == Some(before[start]));
        assert_eq!(id(&temp), Some(guid));
        m.remove(temp.as_raw(), initial.as_raw()).ok().unwrap();
        assert!(wait(2000, || desktop_snapshot() == Some((before.clone(), start))));
        println!("temporary desktop removed, initial order and active ID restored");
        assert!(result.is_some());
    }
}
