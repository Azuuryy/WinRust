use super::*;

fn sample(n: usize, current: usize) -> Row {
    let ids = (0..n).map(|i| [i as u8; 16]).collect();
    let mut row = Row::new(ids, current);
    row.native_actions = true;
    row.arrange(sc(600), sc(200), sc(560), false);
    row
}

#[test]
fn alt_tab_has_no_strip_or_extra_height_even_after_task_view() {
    clear();
    assert_eq!(measure(900, false), (0, 0));
    ROW.set(Some(sample(2, 0)));
    assert!(active());
    assert!(measure(900, false).1 > 0);
    clear();
    assert!(!active() && !focused());
    assert_eq!(measure(900, true), (0, 0));
    assert!(!unsafe { navigate(null_mut(), false, true) });
}

#[test]
fn arrows_only_reach_desktops_below_the_last_window_row() {
    let mut row = sample(2, 1);
    assert!(!row.step(false, true, false, false));
    assert!(!row.step(false, false, true, false));
    assert!(row.step(false, true, true, false));
    assert_eq!(row.selected(), Some(Action::Go(1)));
    assert!(row.step(true, false, true, false));
    assert_eq!(row.selected(), Some(Action::Go(0)));
    assert!(row.step(true, false, true, false));
    assert_eq!(row.selected(), Some(Action::New));
    assert!(row.step(true, true, true, false));
    assert_eq!(row.selected(), None);
}

#[test]
fn empty_desktop_keeps_keyboard_focus_and_does_not_offer_to_close_the_last_one() {
    let mut row = sample(1, 0);
    row.arrange(sc(600), sc(150), sc(560), true);
    assert_eq!(row.selected(), Some(Action::Go(0)));
    assert!(row.close_rect(0).is_none());
    assert!(row.step(true, true, true, true));
    assert_eq!(row.selected(), Some(Action::Go(0)));
    assert!(row.step(false, false, true, true));
    assert_eq!(row.selected(), Some(Action::New));
}

#[test]
fn paged_desktops_are_reachable_and_hit_boxes_match_their_labels() {
    for scale in [1.0, 1.5, 2.0] {
        let old = SCALE.replace(scale);
        let mut row = sample(19, 17);
        row.arrange(sc(480), sc(150), sc(440), true);
        assert!(row.slots < 19);
        for _ in 0..20 {
            let selected = row.selected().unwrap();
            let mut found = false;
            for &(r, raw) in &row.buttons {
                assert!(r.left >= 0 && r.right <= sc(480) && r.top >= 0 && r.bottom <= sc(150));
                let hit = row.hit((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                assert_eq!(hit, row.resolve(raw));
                found |= hit == Some(selected);
            }
            assert!(found);
            row.step(false, false, true, true);
        }
        SCALE.set(old);
    }
}

#[test]
fn dragging_off_close_cancels_the_press() {
    let row = sample(2, 0);
    let r = row.close_rect(0).unwrap();
    ROW.set(Some(row));
    press(r.left + 1, r.top + 1);
    assert!(unsafe { release(-1, -1) });
    assert!(active());
    clear();
}

#[test]
fn offscreen_strip_paints_only_in_task_view() {
    unsafe {
        let scale = SCALE.replace(1.0);
        let mut token = 0usize;
        let mut startup: GdiplusStartupInput = zeroed();
        startup.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &startup, null_mut());
        let dc = CreateCompatibleDC(null_mut());
        let screen = GetDC(null_mut());
        let bmp = CreateCompatibleBitmap(screen, 600, 220);
        ReleaseDC(null_mut(), screen);
        assert!(!dc.is_null() && !bmp.is_null());
        let old = SelectObject(dc, bmp);
        let clip = RECT { left: 0, top: 0, right: 600, bottom: 220 };
        PatBlt(dc, 0, 0, 600, 220, BLACKNESS);
        let row = sample(2, 0);
        let first = row.buttons[0].0;
        let (x, y) = ((first.left + first.right) / 2, first.bottom - 4);
        ROW.set(Some(row));
        paint(dc, clip);
        let mark = GetPixel(dc, x, y);
        let untouched = GetPixel(dc, x, 20);
        clear();
        PatBlt(dc, 0, 0, 600, 220, BLACKNESS);
        paint(dc, clip);
        let normal = GetPixel(dc, x, y);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        if token != 0 { windows_sys::Win32::Graphics::GdiPlus::GdiplusShutdown(token); }
        SCALE.set(scale);
        assert_eq!(untouched, 0);
        assert_eq!(normal, 0);
        assert_ne!(mark, normal);
    }
}

#[test]
fn every_visible_desktop_has_its_own_close_hit_target() {
    let mut row = sample(10, 0);
    for first in (0..10).step_by(row.slots) {
        row.first = first;
        for i in first..(first + row.slots).min(10) {
            let close = row.close_rect(i).unwrap();
            assert_eq!(row.hit(close.left + 1, close.top + 1), Some(Action::Close(i)));
            assert_eq!(row.hit(close.left - 1, close.top + 1), Some(Action::Go(i)));
        }
    }
}

#[test]
fn keyboard_fallback_only_offers_closing_the_active_desktop() {
    let mut row = sample(2, 0);
    row.native_actions = false;
    assert!(row.close_rect(0).is_some());
    assert!(row.close_rect(1).is_none());
}
