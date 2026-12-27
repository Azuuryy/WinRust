//! Windows 11 23H2 Immersive Shell service. Internal COM layouts vary even
//! for the same IID, so never use this layout on another build family.
use super::*;
use windows::{
    core::{GUID, HRESULT},
    Win32::{System::Com::{CLSCTX_LOCAL_SERVER, IServiceProvider, CoUninitialize}, UI::Shell::Common::IObjectArray},
};

const SHELL: GUID = GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239);
const SERVICE: GUID = GUID::from_u128(0xc5e0cdca_7b6e_41b2_9fc4_d93975cc467b);

#[windows::core::interface("3f07f4be-b107-441a-af0f-39d82529072c")]
unsafe trait IDesktop: windows::core::IUnknown {
    fn visible_unused(&self) -> HRESULT;
    fn id(&self, out: *mut GUID) -> HRESULT;
}

// 22631.3085+ only. 24H2 inserts another switch method before create.
#[windows::core::interface("53f5ca0b-158f-4124-900c-057158060b27")]
unsafe trait IDesktops: windows::core::IUnknown {
    fn count_unused(&self) -> HRESULT;
    fn move_view_unused(&self) -> HRESULT;
    fn can_move_unused(&self) -> HRESULT;
    fn current(&self, out: *mut Option<IDesktop>) -> HRESULT;
    fn list(&self, out: *mut Option<IObjectArray>) -> HRESULT;
    fn adjacent_unused(&self) -> HRESULT;
    fn switch_to(&self, target: *mut std::ffi::c_void) -> HRESULT;
    fn create(&self, out: *mut Option<IDesktop>) -> HRESULT;
    fn reorder_unused(&self) -> HRESULT;
    fn remove(&self, target: *mut std::ffi::c_void, fallback: *mut std::ffi::c_void) -> HRESULT;
}

pub(super) fn bytes(id: GUID) -> [u8; 16] {
    let mut b = id.to_u128().to_be_bytes();
    b[..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    b
}

unsafe fn id(d: &IDesktop) -> Option<[u8; 16]> {
    let mut value = GUID::zeroed();
    d.id(&mut value).ok().ok()?;
    Some(bytes(value))
}

fn supported() -> bool {
    i18n::windows_build() == 22631 && i18n::reg::get_dword(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "UBR").is_some_and(|v| v >= 3085)
}

unsafe fn manager() -> Option<IDesktops> {
    if !supported() { return None; }
    CoCreateInstance::<_, IServiceProvider>(&SHELL, None, CLSCTX_LOCAL_SERVER).ok()?.QueryService::<IDesktops>(&SERVICE).ok()
}

unsafe fn find(m: &IDesktops, target: [u8; 16]) -> Option<IDesktop> {
    let mut array = None;
    m.list(&mut array).ok().ok()?;
    let array = array?;
    (0..array.GetCount().ok()?).filter_map(|i| array.GetAt::<IDesktop>(i).ok()).find(|d| id(d) == Some(target))
}

struct Apartment;
impl Drop for Apartment { fn drop(&mut self) { unsafe { CoUninitialize() } } }

/// None permits a keyboard fallback only before a command has been attempted.
pub(super) unsafe fn apply(a: Action, ids: &[[u8; 16]], current: usize) -> Option<bool> {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
    let _apt = Apartment;
    let m = manager()?;
    let mut active = None;
    m.current(&mut active).ok().ok()?;
    let active = active?;
    if id(&active)? != ids[current] { return Some(false); }
    match a {
        Action::Go(i) => {
            let target = find(&m, ids[i])?;
            Some(m.switch_to(target.as_raw()).is_ok())
        }
        Action::Close(i) => {
            let to = fallback(i, current, ids.len())?;
            let target = find(&m, ids[i])?;
            let keep = find(&m, ids[to])?;
            Some(m.remove(target.as_raw(), keep.as_raw()).is_ok())
        }
        Action::New => {
            let mut created = None;
            if m.create(&mut created).is_err() { return Some(false); }
            Some(created.is_some_and(|d| m.switch_to(d.as_raw()).is_ok()))
        }
        _ => Some(false),
    }
}

fn fallback(target: usize, active: usize, count: usize) -> Option<usize> {
    if count < 2 || target >= count || active >= count { return None; }
    Some(if active != target { active } else if target == 0 { 1 } else { target - 1 })
}

#[test]
fn closing_preserves_the_active_or_adjacent_desktop() {
    assert_eq!(fallback(2, 0, 3), Some(0));
    assert_eq!(fallback(0, 0, 3), Some(1));
    assert_eq!(fallback(2, 2, 3), Some(1));
    assert_eq!(fallback(0, 0, 1), None);
    assert_eq!(fallback(3, 0, 3), None);
}

#[test]
#[ignore = "read-only check against an interactive Windows 11 23H2 session"]
fn live_registry_matches_the_shell() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let _apt = Apartment;
        let (ids, index) = desktop_snapshot().unwrap();
        let m = manager().unwrap();
        let mut active = None;
        m.current(&mut active).ok().unwrap();
        assert_eq!(id(&active.unwrap()), Some(ids[index]));
        for guid in ids { assert!(find(&m, guid).is_some()); }
    }
}

#[test]
#[ignore = "creates one disposable desktop, switches there and back, then removes only that GUID"]
fn live_temporary_desktop() {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        let _apt = Apartment;
        let (before, start) = desktop_snapshot().unwrap();
        let m = manager().unwrap();
        let initial = find(&m, before[start]).unwrap();
        let mut created = None;
        m.create(&mut created).ok().unwrap();
        let temp = created.unwrap();
        let guid = id(&temp).unwrap();
        assert!(!before.contains(&guid));
        let wait_for = |expected| {
            for _ in 0..60 {
                thread::sleep(std::time::Duration::from_millis(50));
                if desktop_snapshot().is_some_and(|(ids, cur)| ids[cur] == expected) {
                    thread::sleep(std::time::Duration::from_millis(600));
                    return desktop_snapshot().is_some_and(|(ids, cur)| ids[cur] == expected);
                }
            }
            false
        };
        let switched = m.switch_to(temp.as_raw()).is_ok() && wait_for(guid);
        let returned = m.switch_to(initial.as_raw()).is_ok() && wait_for(before[start]);
        println!("switched={switched} returned={returned}");
        assert_eq!(id(&temp), Some(guid));
        m.remove(temp.as_raw(), initial.as_raw()).ok().unwrap();
        assert!(wait_for(before[start]));
        assert_eq!(desktop_snapshot(), Some((before, start)));
        assert!(switched && returned);
    }
}
