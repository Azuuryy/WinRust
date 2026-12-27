//! topbar: fills the Alt+Tab grid. Icons and previews come one card per message: a slow one (a busy window, a Store icon
//! not loaded yet) then holds up neither the next Tab nor the release of Alt, which used to wait for every card.

use super::*;

pub(super) const SW_LOAD: u32 = WM_APP + 54; // fill card wp of the layout lp

thread_local! {
    static SW_ERA: Cell<(isize, u64)> = const { Cell::new((0, 0)) }; // number of the layout being filled, and since when
}

/// The cards were laid out anew: fill them from the first.
pub(super) unsafe fn start(sw: HWND) {
    let era = SW_ERA.get().0 + 1;
    SW_ERA.set((era, now_ms()));
    PostMessageW(sw, SW_LOAD, 0, era);
}

/// The grid closed: what is still on its way belongs to no card.
pub(super) fn stop() { SW_ERA.set((SW_ERA.get().0 + 1, 0)); }

/// Register the whole Task View grid before revealing it. Only icon lookups may spill
/// into subsequent messages. A new layout or Escape invalidates the batch.
pub(super) unsafe fn prepare(sw: HWND, wins: &[HWND]) -> bool {
    let era = SW_ERA.get().0 + 1;
    let start = now_ms();
    SW_ERA.set((era, start));
    let current = || SW_ERA.get().0 == era && desktop_row::active();
    let rects = SW_CARDS.with_borrow(|(r, _)| r.clone());
    if wins.len() != rects.len() { return false; }
    for (k, (&w, r)) in wins.iter().zip(&rects).enumerate() {
        let thumb = thumbs::register_card(sw, w, r);
        SW_CARDS.with_borrow_mut(|(_, ids)| ids[k] = thumb);
    }
    for (k, &w) in wins.iter().enumerate() {
        // Avoid starting more slow lookups after two frames at 60 Hz.
        if defer_icon(now_ms().saturating_sub(start), IsHungAppWindow(w) != 0) {
            PostMessageW(sw, SW_LOAD, k, era);
            break;
        }
        if !thumbs::next_icon(sw, w, current) { return false; }
    }
    thumbs::take_exe_icons();
    current()
}

fn defer_icon(elapsed: u64, hung: bool) -> bool { elapsed >= 32 || hung }

pub(super) unsafe fn card(sw: HWND, k: usize, era: isize) {
    let current = || SW_ERA.get().0 == era;
    let Some(w) = SW.with_borrow(|(v, _)| v.get(k).copied()).filter(|_| current()) else { return };
    let Some(r) = SW_CARDS.with_borrow(|(r, _)| r.get(k).copied()) else { return };
    if desktop_row::active() {
        if !thumbs::next_icon(sw, w, current) { return; }
    } else {
        let Some(thumb) = thumbs::next_card(sw, w, &r, current) else { return };
        SW_CARDS.with_borrow_mut(|(_, ids)| ids[k] = thumb);
    }
    invalidate_sw_cards(sw, &[Some(k)]);
    if now_ms().saturating_sub(SW_ERA.get().1) > 50 { UpdateWindow(sw); } // slow: show what there is, a paint would wait for the last card
    PostMessageW(sw, SW_LOAD, k + 1, era);
}

#[test]
fn task_view_defers_slow_icon_lookups() {
    assert!(!defer_icon(0, false));
    assert!(defer_icon(0, true));
    assert!(defer_icon(32, false));
}
