//! Composite live DWM thumbnails in monitor coordinates. No screenshot cache.
use super::*;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows_sys::Win32::Graphics::Dwm::*;

struct Layer(isize);
impl Drop for Layer {
    fn drop(&mut self) { unsafe { DwmUnregisterThumbnail(self.0); } }
}

thread_local! {
    static LAYERS: RefCell<Vec<Layer>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn clear() { LAYERS.take(); }

pub(super) fn area(card: RECT, mon: RECT) -> RECT {
    let w = (card.right - card.left - sc(12)).max(1);
    let h = (card.bottom - card.top - sc(42)).max(1);
    let mw = (mon.right - mon.left).max(1);
    let mh = (mon.bottom - mon.top).max(1);
    let scale = (w as f64 / mw as f64).min(h as f64 / mh as f64);
    let (dw, dh) = ((mw as f64 * scale).round() as i32, (mh as f64 * scale).round() as i32);
    let left = (card.left + card.right - dw) / 2;
    let top = card.top + sc(32) + (h - dh) / 2;
    RECT { left, top, right: left + dw, bottom: top + dh }
}

// Crop windows spanning monitors, including displays left of the primary.
fn project(window: RECT, mon: RECT, dest: RECT, size: SIZE) -> Option<(RECT, RECT)> {
    let axis = |a: i32, b: i32, lo: i32, hi: i32, x: i32, y: i32, src: i32| {
        let (l, r) = (a.max(lo), b.min(hi));
        if l >= r || src <= 0 { return None; }
        let map = |p, origin, span, pixels| ((p - origin) as f64 * pixels as f64 / span as f64).round() as i32;
        let s = map(l, a, b-a, src);
        let t = map(r, a, b-a, src);
        let u = x + map(l, lo, hi-lo, y-x);
        let v = x + map(r, lo, hi-lo, y-x);
        (s < t && u < v).then_some((s, t, u, v))
    };
    let (l, r, left, right) = axis(window.left, window.right, mon.left, mon.right, dest.left, dest.right, size.cx)?;
    let (t, b, top, bottom) = axis(window.top, window.bottom, mon.top, mon.bottom, dest.top, dest.bottom, size.cy)?;
    Some((RECT { left: l, right: r, top: t, bottom: b }, RECT { left, top, right, bottom }))
}

unsafe fn layer(host: HWND, w: HWND, mon: RECT, dest: RECT) -> Option<Layer> {
    let mut bounds: RECT = zeroed();
    let mut affinity = WDA_NONE;
    if GetWindowRect(w, &mut bounds) == 0 || !thumbs::rects_intersect(mon, bounds)
        || (GetWindowDisplayAffinity(w, &mut affinity) != 0 && affinity != WDA_NONE) { return None; }
    let mut handle = 0;
    if DwmRegisterThumbnail(host, w, &mut handle) < 0 { return None; }
    let layer = Layer(handle);
    let mut size: SIZE = zeroed();
    if DwmQueryThumbnailSourceSize(handle, &mut size) < 0 { return None; }
    let (src, dst) = project(bounds, mon, dest, size)?;
    let properties = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
        rcDestination: dst, rcSource: src, opacity: 255, fVisible: 1, fSourceClientAreaOnly: 0,
    };
    (DwmUpdateThumbnailProperties(handle, &properties) >= 0).then_some(layer)
}

unsafe extern "system" fn collect_window(w: HWND, p: LPARAM) -> i32 {
    if IsWindowVisible(w) != 0 && IsIconic(w) == 0
        && GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid != std::process::id() { (*(p as *mut Vec<HWND>)).push(w); }
    }
    1
}

pub(in crate::switcher) unsafe fn refresh() {
    clear();
    let host = SWWND.get();
    if host.is_null() || !active() { return; }
    let mon = SW_MON.get();
    let targets = ROW.with_borrow(|row| {
        let Some(row) = row else { return vec![] };
        row.buttons.iter().filter_map(|&(r, raw)| {
            let Action::Go(i) = row.resolve(raw)? else { return None };
            Some((row.ids[i], area(r, mon), i == row.current))
        }).collect::<Vec<_>>()
    });
    let shell = FindWindowW(wide("Progman").as_ptr(), wide("rs-desktop").as_ptr());
    let manager: Option<IVirtualDesktopManager> = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok();
    let mut windows: Vec<HWND> = vec![];
    EnumWindows(Some(collect_window), &mut windows as *mut _ as LPARAM);
    let mut surfaces = vec![];
    for w in windows {
        if w == shell { continue; }
        let guid = manager.as_ref().and_then(|m| m.GetWindowDesktopId(windows::Win32::Foundation::HWND(w)).ok()).map(native::bytes);
        let listed = SW.with_borrow(|(wins, _)| wins.contains(&w));
        let Some(&(desktop, _, _)) = targets.iter().find(|(id, _, current)| {
            guid.map_or(listed && *current, |owner| owner == *id)
        }) else { continue };
        surfaces.push((w, desktop));
    }
    frames::filter(&mut surfaces);
    if !active() { return; }
    let mut layers = Vec::new();
    if !shell.is_null() {
        for &(_, rect, _) in &targets { layers.extend(layer(host, shell, mon, rect)); }
    }
    for (w, desktop) in surfaces.into_iter().take(80).rev() {
        if let Some(&(_, rect, _)) = targets.iter().find(|(id, _, _)| *id == desktop) {
            layers.extend(layer(host, w, mon, rect));
        }
    }
    if active() { LAYERS.set(layers); }
}

#[test]
fn clips_to_the_monitor_and_keeps_source_proportions() {
    let mon = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
    let win = RECT { left: -960, top: 0, right: 960, bottom: 1080 };
    let screen = RECT { left: 10, top: 20, right: 202, bottom: 128 };
    let size = SIZE { cx: 1920, cy: 1080 };
    let (src, dst) = project(win, mon, screen, size).unwrap();
    assert_eq!((src.left, src.right, dst.left, dst.right), (0, 960, 106, 202));
    assert_eq!((dst.top, dst.bottom), (20, 128));
    assert!(project(screen, mon, screen, size).is_none());
}
