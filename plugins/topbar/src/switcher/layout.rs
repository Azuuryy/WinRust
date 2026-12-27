use super::*;

/// Sizes the switcher for its windows (centered on its monitor) and puts the live previews on the cards.
pub(crate) unsafe fn sw_layout(sw: HWND) {
    SW_HOVER.set(None);
    SW_ON_X.set(false);
    let pt = cursor();
    SW_PT.set(Some(pt));
    let mon = SW_MON.get();
    let (scr, sch) = (mon.right - mon.left, mon.bottom - mon.top);
    let pad = sc(thumbs::GAP) + sc(4);
    let wins = SW.with_borrow(|(v, _)| v.clone());
    let k = if opt(Opt::BigAltTab) != 0 { 5 } else { 3 }; // halves: bigger than the hover previews (#190)
    let available = scr * 9 / 10 - 2 * pad;
    let (minimum, extra) = desktop_row::measure(available, wins.is_empty());
    let header = desktop_row::catalog::header();
    let minimum = if header > 0 { minimum.max(sc(226).min(available)) } else { minimum };
    let (mut rects, tw, th) = thumbs::grid(wins.len(), available, sch * 8 / 10 - 2 * pad - extra - header, sc(thumbs::CARD_W * k / 2), sc(thumbs::CARD_H * k / 2), sc(thumbs::GAP));
    let left = pad + (minimum - tw).max(0) / 2;
    rects.iter_mut().for_each(|r| *r = RECT { left: r.left + left, top: r.top + pad + header, right: r.right + left, bottom: r.bottom + pad + header });
    let (w, h) = (tw.max(minimum) + 2 * pad, th + 2 * pad + extra + header);
    desktop_row::catalog::layout(w, pad);
    desktop_row::layout(w, h - pad, available, wins.is_empty());
    SW_CARDS.with_borrow_mut(|(_, ids)| thumbs::unregister(sw, ids));
    SetWindowRgn(sw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(18), rr(18)), 1);
    let task_view = desktop_row::active();
    let opening = task_view && IsWindowVisible(sw) == 0;
    let flags = if opening { SWP_NOACTIVATE } else { SWP_NOACTIVATE | SWP_SHOWWINDOW };
    SetWindowPos(sw, HWND_TOPMOST, mon.left + (scr - w) / 2, mon.top + (sch - h) / 2, w, h, flags);
    SW_CARDS.set((rects, wins.iter().map(|_| None).collect()));
    let under = SW_CARDS.with_borrow(|(r, _)| thumbs::card_at(r, pt.0, pt.1));
    switcher_hover::reset(sw, under);
    if !task_view { return load::start(sw); }
    load::stop();
    desktop_row::preview::refresh();
    if !desktop_row::active() || !load::prepare(sw, &wins) { return; }
    if opening {
        // Keep DWM's first composition (including the icon fallback under each live preview)
        // off screen. The popup stays usable on systems where cloaking is unavailable.
        let cloaked = cloak(sw, true);
        ShowWindow(sw, SW_SHOWNOACTIVATE);
        InvalidateRect(sw, null(), 0);
        UpdateWindow(sw);
        if cloaked {
            windows_sys::Win32::Graphics::Dwm::DwmFlush();
            cloak(sw, false);
        }
    }
}

unsafe fn cloak(sw: HWND, hidden: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    let value = hidden as i32;
    DwmSetWindowAttribute(sw, DWMWA_CLOAK as u32, (&value as *const i32).cast(), 4) >= 0
}

#[test]
#[ignore = "interactive DWM: verify a prepared offscreen Task View popup before first display"]
fn live_prepared_popup() {
    unsafe {
        let create = |x, name: &str| CreateWindowExW(WS_EX_TOOLWINDOW, wide("STATIC").as_ptr(), wide(name).as_ptr(),
            WS_POPUP, x, -28000, 640, 360, null_mut(), null_mut(), null_mut(), null());
        let src = create(-28000, "Source");
        let host = create(-26000, "Task View");
        assert!(!host.is_null() && !src.is_null());
        ShowWindow(src, SW_SHOWNOACTIVATE);
        desktop_row::open();
        SWWND.set(host);
        SW.set((vec![src], 0));
        SW_CARDS.set((vec![RECT {left:20,top:20,right:350,bottom:260}], vec![None]));
        let ready = load::prepare(host, &[src]);
        let registered = SW_CARDS.with_borrow(|(_, ids)| ids[0].is_some());
        let hidden = IsWindowVisible(host) == 0;
        let masked = cloak(host, true);
        ShowWindow(host, SW_SHOWNOACTIVATE);
        UpdateWindow(host);
        windows_sys::Win32::Graphics::Dwm::DwmFlush();
        let revealed = cloak(host, false);
        load::stop();
        SW_CARDS.with_borrow_mut(|(_, ids)| thumbs::unregister(host, ids));
        SW_CARDS.take();
        SW.take();
        SWWND.set(null_mut());
        desktop_row::clear();
        DestroyWindow(host);
        DestroyWindow(src);
        println!("ready={ready} thumbnail={registered} hidden={hidden} masked={masked} revealed={revealed}");
        assert!(ready && registered && hidden && masked && revealed);
    }
}
