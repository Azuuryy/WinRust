//! DWM can expose both a Store app frame and its detached content on an inactive desktop.
use super::*;

const FRAME: &str = "ApplicationFrameWindow";
const CORE: &str = "Windows.UI.Core.CoreWindow";
type Id = [u8; 16];

struct Part {
    desktop: Id,
    title: String,
    app: String,
}

fn paired(core: &Part, frame: &Part) -> bool {
    core.desktop == frame.desktop && !core.title.is_empty() && core.title == frame.title
        && (core.app.is_empty() || frame.app.is_empty() || core.app.eq_ignore_ascii_case(&frame.app))
}

unsafe fn detached(w: HWND) -> bool {
    let mut cloak = 0u32;
    windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(w, 14, (&mut cloak as *mut u32).cast(), 4);
    cloak == 2 && GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION == 0
}

/// Preserve every frame, unrelated windows and unpaired content, regardless of enumeration order.
pub(super) unsafe fn filter(items: &mut Vec<(HWND, Id)>) {
    let mut cores = vec![];
    let mut frames = vec![];
    for &(w, desktop) in items.iter() {
        match apps::window_class(w).as_str() {
            CORE if detached(w) => cores.push((w, desktop)),
            FRAME => frames.push((w, desktop)),
            _ => {}
        }
    }
    if cores.is_empty() || frames.is_empty() { return; }
    let frames: Vec<_> = frames.into_iter().map(|(w, desktop)| Part {
        desktop, title: win_title(w), app: win_aumid(w),
    }).collect();
    for (w, desktop) in cores {
        let core = Part { desktop, title: win_title(w), app: proc_aumid(pid_of(w)) };
        if frames.iter().any(|frame| paired(&core, frame)) {
            items.retain(|(candidate, _)| *candidate != w);
        }
    }
}

#[test]
fn paired_content_must_match_desktop_title_and_known_app() {
    let part = |desk, title: &str, app: &str| Part { desktop: [desk;16], title: title.into(), app: app.into() };
    let core = part(2, "Security", "Package!App");
    assert!(paired(&core, &part(2, "Security", "package!app")));
    assert!(paired(&core, &part(2, "Security", "")));
    assert!(!paired(&core, &part(1, "Security", "Package!App")));
    assert!(!paired(&core, &part(2, "Settings", "Package!App")));
    assert!(!paired(&core, &part(2, "Security", "Other!App")));
}

#[test]
#[ignore = "read only: open Windows Security on another desktop before running"]
fn live_security_has_one_card_per_frame() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        open();
        catalog::select_all_for_test(true);
        let mut raw = Vec::<HWND>::new();
        EnumWindows(Some(collect_desktops), &mut raw as *mut _ as LPARAM);
        let security = |w| matches!(win_title(w).as_str(), "Windows Security" | "Sécurité Windows");
        let frames: Vec<_> = raw.iter().copied().filter(|&w| security(w) && apps::window_class(w) == FRAME).collect();
        assert!(!frames.is_empty());
        assert!(raw.iter().any(|&w| security(w) && apps::window_class(w) == CORE && detached(w)));
        let mut wins = Vec::new();
        EnumWindows(Some(collect), &mut wins as *mut _ as LPARAM);
        catalog::populate(&mut wins);
        let cards: Vec<_> = wins.into_iter().filter(|&w| security(w)).collect();
        assert_eq!(cards, frames);
        assert!(cards.iter().all(|&w| catalog::label(w).is_some()));
        println!("verified {} frame(s), no duplicate content card", cards.len());
        clear();
        windows::Win32::System::Com::CoUninitialize();
    }
}
