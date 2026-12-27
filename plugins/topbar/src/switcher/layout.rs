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
    SetWindowPos(sw, HWND_TOPMOST, mon.left + (scr - w) / 2, mon.top + (sch - h) / 2, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    SW_CARDS.set((rects, wins.iter().map(|_| None).collect()));
    let under = SW_CARDS.with_borrow(|(r, _)| thumbs::card_at(r, pt.0, pt.1));
    switcher_hover::reset(sw, under);
    desktop_row::preview::refresh();
    load::start(sw);
}
