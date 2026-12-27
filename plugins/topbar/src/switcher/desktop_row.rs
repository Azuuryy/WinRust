//! Desktop strip shared by Win+Tab and the Task View button, never initialized by Alt+Tab.
use super::*;

mod action;
mod frames;
mod native;
pub(crate) mod catalog;
pub(super) mod drag;
pub(super) mod preview;
use action::Action;

thread_local! {
    static ROW: RefCell<Option<Row>> = const { RefCell::new(None) };
}

struct Row {
    ids: Vec<[u8; 16]>,
    current: usize,
    native_actions: bool,
    labels: Vec<String>,
    focus: Option<usize>, // 0..count desktops, then the new desktop button
    hover: Option<Action>,
    pressed: Option<Action>,
    first: usize,
    slots: usize,
    buttons: Vec<(RECT, Action)>,
}

impl Row {
    fn new(ids: Vec<[u8; 16]>, current: usize) -> Self {
        let labels = ids.iter().enumerate().map(|(i, id)| {
            read_custom_name(id).unwrap_or_else(|| default_desktop_name(i))
        }).collect();
        Self { ids, current, native_actions: native::supported(), labels, focus: None, hover: None, pressed: None, first: 0, slots: 0, buttons: vec![] }
    }

    fn dimensions(&self, available: i32) -> (usize, i32) {
        let n = self.ids.len();
        let fixed = sc(52);
        let room = available - fixed;
        if room >= n as i32 * sc(148) {
            (n, available.min(fixed + n as i32 * sc(194)))
        } else {
            (((room - sc(80)) / sc(158)).max(1) as usize, available)
        }
    }

    fn arrange(&mut self, width: i32, bottom: i32, available: i32, empty: bool) {
        let (slots, span) = self.dimensions(available);
        self.slots = slots;
        if empty && self.focus.is_none() { self.focus = Some(self.current); }
        let target = self.focus.filter(|&i| i < self.ids.len()).unwrap_or(self.current);
        self.first = (target / slots) * slots;
        self.buttons.clear();
        self.pressed = None;
        self.hover = None;
        let mut x = (width - span) / 2;
        let mut add = |w: i32, a| {
            let r = RECT { left: x + sc(3), top: bottom - sc(128), right: x + w - sc(3), bottom };
            self.buttons.push((r, a));
            x += w;
        };
        let paged = slots < self.ids.len();
        let fixed = sc(52) + if paged { sc(80) } else { 0 };
        if paged { add(sc(40), Action::Prev); }
        for i in 0..slots { add((span - fixed) / slots as i32, Action::Go(i)); }
        if paged { add(sc(40), Action::Next); }
        add(sc(52), Action::New);

    }

    fn resolve(&self, a: Action) -> Option<Action> {
        match a {
            Action::Go(i) => (self.first + i < self.ids.len()).then_some(Action::Go(self.first + i)),
            Action::Prev if self.first == 0 => None,
            Action::Next if self.first + self.slots >= self.ids.len() => None,
            _ => Some(a),
        }
    }

    fn close_rect(&self, index: usize) -> Option<RECT> {
        if self.ids.len() <= 1 || (!self.native_actions && index != self.current) { return None; }
        let r = self.buttons.iter().find(|(_, a)| self.resolve(*a) == Some(Action::Go(index)))?.0;
        Some(RECT { left: r.right - sc(29), right: r.right - sc(5), top: r.top + sc(4), bottom: r.top + sc(28) })
    }

    fn hit(&self, x: i32, y: i32) -> Option<Action> {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        let (_, raw) = self.buttons.iter().find(|(r, _)| inside(r))?;
        let a = self.resolve(*raw)?;
        if let Action::Go(i) = a && self.close_rect(i).as_ref().is_some_and(inside) {
            return Some(Action::Close(i));
        }
        Some(a)
    }

    fn selected(&self) -> Option<Action> {
        self.focus.map(|i| if i == self.ids.len() { Action::New } else { Action::Go(i) })
    }

    fn step(&mut self, back: bool, vertical: bool, bottom: bool, empty: bool) -> bool {
        let n = self.ids.len();
        if let Some(i) = self.focus {
            if vertical {
                if back && !empty { self.focus = None; }
            } else {
                self.focus = Some(if back { (i + n) % (n + 1) } else { (i + 1) % (n + 1) });
            }
        } else if vertical && !back && bottom {
            self.focus = Some(self.current);
        } else { return false; }
        if let Some(i) = self.focus.filter(|&i| i < n) { self.first = i / self.slots * self.slots; }
        self.hover = None;
        true
    }
}

pub(crate) fn manual_switch() { action::cancel(); }

pub(super) fn open() {
    action::cancel();
    ROW.set(desktop_snapshot().map(|(ids, current)| Row::new(ids, current)));
}

pub(super) fn clear() { drag::clear(); catalog::clear(); preview::clear(); ROW.take(); }
pub(super) fn active() -> bool { ROW.with_borrow(Option::is_some) }
pub(crate) fn focused() -> bool { ROW.with_borrow(|r| r.as_ref().is_some_and(|r| r.focus.is_some())) }

pub(super) fn measure(available: i32, empty: bool) -> (i32, i32) {
    ROW.with_borrow(|row| row.as_ref().map_or((0, 0), |r| (r.dimensions(available).1, sc(if empty { 128 } else { 142 }))))
}

pub(super) fn layout(width: i32, bottom: i32, available: i32, empty: bool) {
    ROW.with_borrow_mut(|row| if let Some(r) = row { r.arrange(width, bottom, available, empty); });
}

pub(crate) unsafe fn paint(dc: HDC, clip: RECT) {
    catalog::paint(dc, clip);
    ROW.with_borrow(|row| {
        let Some(row) = row else { return };
        for &(r, raw) in &row.buttons {
            let Some(a) = row.resolve(raw) else { continue };
            if !thumbs::rects_intersect(r, clip) { continue; }
            let active = a == Action::Go(row.current);
            let focused = if drag::active() { drag::target() == Some(a) } else { row.selected() == Some(a) };
            let hot = row.hover == Some(a);
            let label = match a {
                Action::Go(i) => row.labels[i].as_str(),
                Action::New => "+", Action::Close(_) => "×", Action::Prev => "‹", Action::Next => "›",
            };
            let bg = if focused { pal().accent } else if hot { mix(pal().hover, pal().text, 0.15) }
                else if active { pal().active } else { pal().hover };
            fill(dc, r, bg, sc(12));
            if matches!(a, Action::Go(_)) {
                let area = preview::area(r, SW_MON.get());
                fill(dc, area, mix(pal().bg, pal().accent, 0.13), sc(6));
            }
            let ink = if focused { on_accent() } else { pal().text };
            let mut text = RECT { left: r.left + sc(5), right: r.right - sc(5), ..r };
            if matches!(a, Action::Go(_)) { text.bottom = r.top + sc(32); }
            if let Action::Go(i) = a && let Some(close) = row.close_rect(i) {
                let over = row.hover == Some(Action::Close(i));
                if over { fill(dc, close, 0x001C_2BC4, sc(6)); }
                thumbs::text_clipped(dc, "×", close, clip, if over { 0x00FF_FFFF } else { ink }, DT_CENTER);
                text.right = close.left;
            }
            thumbs::text_clipped(dc, label, text, clip, ink, DT_CENTER);
            if active {
                let mid = (r.left + r.right) / 2;
                let mark = RECT { left: mid - sc(12), right: mid + sc(12), top: r.bottom - sc(5), bottom: r.bottom - sc(2) };
                fill(dc, mark, if focused { ink } else { pal().accent }, sc(3));
            }
        }
    });
}

pub(super) unsafe fn navigate(sw: HWND, back: bool, vertical: bool) -> bool {
    if !active() { return false; }
    let (empty, selected) = SW.with_borrow(|(wins, i)| (wins.is_empty(), *i));
    let bottom = SW_CARDS.with_borrow(|(cards, _)| cards.get(selected).is_none_or(|r| cards.last().is_none_or(|last| r.top == last.top)));
    let page = ROW.with_borrow(|row| row.as_ref().map(|r| r.first));
    let handled = ROW.with_borrow_mut(|r| r.as_mut().is_some_and(|r| r.step(back, vertical, bottom, empty)));
    if handled {
        if page != ROW.with_borrow(|row| row.as_ref().map(|r| r.first)) { preview::refresh(); }
        switcher_hover::cancel(sw);
        InvalidateRect(sw, null(), 0);
    }
    handled || empty
}

pub(super) unsafe fn hover(sw: HWND, x: i32, y: i32, on_card: bool) {
    let changed = ROW.with_borrow_mut(|row| {
        let Some(r) = row else { return false };
        let old = (r.hover, r.focus);
        r.hover = r.hit(x, y);
        if on_card { r.focus = None; }
        old != (r.hover, r.focus)
    });
    if changed { InvalidateRect(sw, null(), 0); }
}

pub(super) fn press(x: i32, y: i32) {
    catalog::press(x,y);
    ROW.with_borrow_mut(|row| if let Some(r) = row { r.pressed = r.hit(x, y); });
}

pub(super) unsafe fn release(x: i32, y: i32) -> bool {
    if catalog::release(x,y) { return true; }
    let mut consumed = false;
    let mut paged = false;
    let action = ROW.with_borrow_mut(|row| {
        let row = row.as_mut()?;
        let pressed = row.pressed.take()?;
        consumed = true;
        let a = row.hit(x, y)?;
        if a != pressed { return None; }
        match a {
            Action::Prev => row.first -= row.slots,
            Action::Next => row.first += row.slots,
            _ => return Some(a),
        }
        paged = true;
        row.focus = Some(row.first);
        row.hover = None;
        None
    });
    if paged { preview::refresh(); }
    if let Some(a) = action { perform(a); }
    else if consumed && !SWWND.get().is_null() { InvalidateRect(SWWND.get(), null(), 0); }
    consumed
}

pub(crate) unsafe fn accept() -> bool {
    let Some(a) = ROW.with_borrow(|r| r.as_ref().and_then(Row::selected)) else { return false };
    perform(a);
    true
}

pub(super) unsafe fn redirect_selected() -> bool {
    if !catalog::all() { return false; }
    let Some(win) = SW.with_borrow(|(v, i)| v.get(*i).copied().and_then(catalog::lookup)) else { return false };
    let other = ROW.with_borrow(|row| {
        let r = row.as_ref()?;
        r.ids.iter().position(|id| *id == win.desktop).filter(|i| *i != r.current)
    });
    let Some(i) = other else { return false };
    dispatch(Action::Go(i), Some(win));
    true
}

unsafe fn perform(a: Action) { dispatch(a, None); }

unsafe fn dispatch(a: Action, win: Option<catalog::Window>) {
    let Some(row) = ROW.take() else { return };
    SWITCHING.store(false, Relaxed);
    // Restoring focus can queue a late foreground request on the old desktop.
    if !matches!(a, Action::Go(i) if i == row.current) { ORIGIN.set(null_mut()); }
    alt_done(true);
    action::run(a, row.ids, row.current, win);
}

#[cfg(test)]
mod tests;
