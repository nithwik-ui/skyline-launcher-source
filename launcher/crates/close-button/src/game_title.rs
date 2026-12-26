//! Rename stock and legacy Skyline captions belonging to the launched game process.
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
            SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTEXT,
        },
    },
    core::BOOL,
};

fn branded(title: &str) -> Option<String> {
    if title.starts_with("Skyline Launcher") {
        return None;
    }
    let suffix = title.strip_prefix("Horizon").or_else(|| title.strip_prefix("Skyline"))?;
    if !suffix.is_empty()
        && !suffix
            .chars()
            .next()
            .is_some_and(|value| matches!(value, ' ' | '·' | '—' | '-' | '['))
    {
        return None;
    }
    Some(format!("Skyline Launcher{suffix}"))
}

struct Search {
    pid: u32,
    changed: bool,
}
#[allow(unsafe_code)]
unsafe extern "system" fn visit(window: HWND, param: LPARAM) -> BOOL {
    // SAFETY: EnumWindows runs synchronously while skyline_title keeps Search alive.
    let search = unsafe { &mut *(param.0 as *mut Search) };
    let mut pid = 0;
    // SAFETY: enumerated HWND and valid writable process-ID output.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    // SAFETY: read-only query of the enumerated handle.
    if pid != search.pid || !unsafe { IsWindowVisible(window) }.as_bool() {
        return BOOL(1);
    }
    let mut text = [0u16; 1024];
    // SAFETY: text is a live UTF-16 output buffer; Windows bounds the write to its length.
    let length = unsafe { GetWindowTextW(window, &mut text) };
    if length <= 0 || length as usize >= text.len() - 1 {
        return BOOL(1);
    }
    let Some(title) = branded(&String::from_utf16_lossy(&text[..length as usize])) else {
        return BOOL(1);
    };
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let mut result = 0;
    // SAFETY: WM_SETTEXT is a system-marshalled cross-process message. Its terminated
    // input is alive during this synchronous, bounded call; a hung game cannot block us.
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_SETTEXT,
            WPARAM(0),
            LPARAM(title.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            Some(&mut result),
        )
    };
    if sent.0 != 0 {
        search.changed = true;
    }
    BOOL(1)
}

/// Only changes recognized game captions on windows owned by this process.
#[allow(unsafe_code)]
pub fn skyline_title(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut search = Search {
        pid,
        changed: false,
    };
    // SAFETY: Search remains live for the complete synchronous enumeration.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) };
    search.changed
}

#[cfg(test)]
mod tests {
    use super::branded;
    #[test]
    fn preserves_game_details_and_ignores_other_captions() {
        assert_eq!(branded("Horizon"), Some("Skyline Launcher".into()));
        assert_eq!(
            branded("Horizon · My world · 60 FPS"),
            Some("Skyline Launcher · My world · 60 FPS".into())
        );
        assert_eq!(branded("Skyline"), Some("Skyline Launcher".into()));
        assert_eq!(branded("Skyline Launcher · My world"), None);
        assert_eq!(branded("HorizonLauncher"), None);
        assert_eq!(branded("Microsoft sign in"), None);
    }
}
