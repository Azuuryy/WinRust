//! Windows virtual desktop order, current desktop and display names.
use super::*;

pub(super) fn session_vd_key() -> Option<String> {
    let mut sid = 0u32;
    (unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut sid) } != 0)
        .then(|| format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{sid}\VirtualDesktops"))
}

fn reg_binary(subkey: &str, value: &str) -> Option<Vec<u8>> {
    let k = wide(subkey);
    let v = wide(value);
    let mut buf = vec![0u8; 1024];
    let mut len = buf.len() as u32;
    let mut r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_BINARY, null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    if r == ERROR_MORE_DATA && len > 0 && len <= 65_536 {
        buf.resize(len as usize, 0);
        r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_BINARY, null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    }
    (r == 0).then(|| {
        buf.truncate(len as usize);
        buf
    })
}

fn read_guid_at(subkey: &str) -> Option<[u8; 16]> {
    reg_binary(subkey, "CurrentVirtualDesktop").and_then(|v| v.try_into().ok())
}

pub(super) fn read_current_guid(session_key: Option<&str>, prefer_session: bool) -> Option<[u8; 16]> {
    if prefer_session {
        session_key.and_then(read_guid_at).or_else(|| read_guid_at(VD_KEY))
    } else {
        read_guid_at(VD_KEY).or_else(|| session_key.and_then(read_guid_at))
    }
}

/// Read the same desktop order and current GUID that the switch OSD uses.
pub(crate) fn desktop_snapshot() -> Option<(Vec<[u8; 16]>, usize)> {
    let ids = reg_binary(VD_KEY, "VirtualDesktopIDs")?;
    let (list, tail) = ids.as_chunks::<16>();
    if !tail.is_empty() { return None; }
    let current = read_current_guid(session_vd_key().as_deref(), false)?;
    let index = list.iter().position(|id| *id == current)?;
    Some((list.to_vec(), index))
}

pub(crate) fn read_custom_name(guid: &[u8; 16]) -> Option<String> {
    let subkey = format!(r"{VD_KEY}\Desktops\{}", format_guid(guid));
    let k = wide(&subkey);
    let v = wide("Name");
    let mut buf = vec![0u16; 256];
    let mut bytes = (buf.len() * 2) as u32;
    let mut r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
    if r == ERROR_MORE_DATA && bytes > 0 && bytes <= 8192 {
        buf.resize((bytes as usize).div_ceil(2), 0);
        r = unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
    }
    if r != 0 {
        return None;
    }
    let units = (bytes as usize / 2).min(buf.len());
    let s = String::from_utf16_lossy(&buf[..units]);
    let trimmed = s.trim_end_matches('\0').trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub(super) fn read_desktop_name(guid: &[u8; 16]) -> Option<String> {
    let custom = read_custom_name(guid);
    let index = reg_binary(VD_KEY, "VirtualDesktopIDs")
        .and_then(|ids| crate::run::index_in(&ids, guid))
        .map(|(i, _)| i);
    resolve_desktop_name(custom.as_deref(), index)
}
