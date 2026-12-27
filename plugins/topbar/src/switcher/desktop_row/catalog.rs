//! Window ownership and the Task View scope selector. Never used by a normal Alt+Tab.
use super::*;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};

const PREF: &str = "topbar-task-view-all.txt";
type Id = [u8; 16];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Window {
    pub(super) raw: usize,
    pub(super) pid: u32,
    pub(super) desktop: Id,
}
impl Window {
    pub(super) unsafe fn matches(self) -> bool {
        self.pid != 0 && pid_of(self.raw as HWND) == self.pid
    }
}

thread_local! {
    static ALL: Cell<bool> = Cell::new(std::fs::read_to_string(appdata_file(PREF)).is_ok_and(|s| s.trim() == "1"));
    static WINDOWS: RefCell<HashMap<HWND, Window>> = RefCell::new(HashMap::new());
    static BUTTON: Cell<Option<RECT>> = const { Cell::new(None) };
    static DOWN: Cell<bool> = const { Cell::new(false) };
}

pub(in crate::switcher) fn all() -> bool { active() && ALL.get() }
pub(super) fn clear() {
    WINDOWS.with_borrow_mut(HashMap::clear);
    BUTTON.set(None);
    DOWN.set(false);
}

pub(super) fn lookup(w: HWND) -> Option<Window> { WINDOWS.with_borrow(|m| m.get(&w).copied()) }

pub(in crate::switcher) unsafe fn populate(wins: &mut Vec<HWND>) {
    let Some((ids, current)) = ROW.with_borrow(|r| r.as_ref().map(|r| (r.ids.clone(), r.current))) else { return };
    let manager: Option<IVirtualDesktopManager> = CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER).ok();
    let mut entries = HashMap::new();
    if ALL.get() && manager.is_some() {
        let mut others: Vec<HWND> = vec![];
        EnumWindows(Some(collect_desktops), &mut others as *mut _ as LPARAM);
        let mut remote = Vec::new();
        for w in others {
            if !wins.contains(&w) {
                let Some(id) = manager.as_ref().and_then(|m| m.GetWindowDesktopId(windows::Win32::Foundation::HWND(w)).ok()).map(native::bytes) else { continue };
                if id == ids[current] || !ids.contains(&id) { continue; }
                remote.push((w, id));
            }
        }
        frames::filter(&mut remote);
        for (w, id) in remote {
            entries.insert(w, Window { raw: w as usize, pid: pid_of(w), desktop: id });
            wins.push(w);
        }
    }
    for &w in wins.iter() {
        entries.entry(w).or_insert_with(|| Window { raw: w as usize, pid: pid_of(w), desktop: ids[current] });
    }
    WINDOWS.set(entries);
}

pub(super) unsafe fn reload() {
    let sw = SWWND.get();
    if !active() || IsWindowVisible(sw) == 0 { return; }
    let mut wins: Vec<HWND> = vec![];
    EnumWindows(Some(collect), &mut wins as *mut _ as LPARAM);
    populate(&mut wins);
    if !all() && i18n::style::alttab_per_monitor() {
        let m = MonitorFromRect(&SW_MON.get(), MONITOR_DEFAULTTONEAREST);
        wins.retain(|&w| MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == m);
    }
    SW.set((wins, 0));
    ROW.with_borrow_mut(|r| if let Some(r) = r { r.focus = None; });
    SW_CLOSE_PRESS.set(None);
    sw_layout(sw);
    InvalidateRect(sw, null(), 0);
}

pub(crate) fn label(w: HWND) -> Option<String> {
    if !all() { return None; }
    let entry = lookup(w)?;
    ROW.with_borrow(|r| {
        let row = r.as_ref()?;
        let i = row.ids.iter().position(|id| *id == entry.desktop)?;
        Some(row.labels[i].clone())
    })
}

pub(in crate::switcher) fn header() -> i32 { if active() { sc(40) } else { 0 } }

pub(in crate::switcher) fn layout(width: i32, pad: i32) {
    if !active() { return; }
    let left = pad;
    BUTTON.set(Some(RECT { left, top: pad, right: (left + sc(226)).min(width - pad), bottom: pad + sc(30) }));
}

fn hit(x: i32, y: i32) -> bool {
    BUTTON.get().is_some_and(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

pub(super) fn press(x: i32, y: i32) { DOWN.set(hit(x,y)); }

pub(super) unsafe fn release(x: i32, y: i32) -> bool {
    if !DOWN.take() { return false; }
    if hit(x,y) {
        let next = !ALL.get();
        ALL.set(next);
        let _ = std::fs::write(appdata_file(PREF), if next { "1" } else { "0" });
        reload();
    }
    true
}

pub(super) unsafe fn paint(dc: HDC, clip: RECT) {
    let Some(r) = BUTTON.get() else { return };
    if !thumbs::rects_intersect(clip, r) { return; }
    let on = ALL.get();
    let title = t!("Все окна", "All windows", ar: "جميع النوافذ", ja: "すべてのウィンドウ", pt: "Todas as janelas", zh: "所有窗口", es: "Todas las ventanas", de: "Alle Fenster", fr: "Toutes les fenêtres", tr: "Tüm pencereler", tw: "所有視窗", ko: "모든 창", uk: "Усі вікна", pl: "Wszystkie okna");
    fill(dc, r, pal().hover, sc(12));
    let track = RECT { left: r.left + sc(9), top: r.top + sc(6), right: r.left + sc(43), bottom: r.bottom - sc(6) };
    fill(dc, track, if on { pal().accent } else { mix(pal().hover, pal().text, 0.28) }, sc(18));
    let x = if on { track.right - sc(15) } else { track.left + sc(3) };
    fill(dc, RECT { left: x, right: x + sc(12), top: track.top + sc(3), bottom: track.bottom - sc(3) },
         if on { on_accent() } else { pal().text }, sc(12));
    thumbs::text_clipped(dc, title, RECT { left: r.left + sc(52), right: r.right - sc(6), ..r }, clip, pal().text, 0);
}

#[cfg(test)]
pub(super) fn select_all_for_test(all: bool) { ALL.set(all); }
