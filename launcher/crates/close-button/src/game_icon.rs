use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            DestroyIcon, EnumWindows, GetWindowThreadProcessId, HICON, IMAGE_ICON, LR_LOADFROMFILE,
            LoadImageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETICON,
        },
    },
    core::{BOOL, PCWSTR},
};

/// Owns a game window's icon until that game exits.
pub struct GameIcon(HICON);
struct Search {
    pid: u32,
    icon: HICON,
}
#[allow(unsafe_code)]
unsafe extern "system" fn visit(window: HWND, param: LPARAM) -> BOOL {
    // SAFETY: EnumWindows calls synchronously with the live Search below.
    let search = unsafe { &*(param.0 as *const Search) };
    let mut pid = 0;
    // SAFETY: the window belongs to EnumWindows; pid is writable.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    if pid == search.pid {
        for kind in [0usize, 1usize] {
            let mut result = 0;
            // SAFETY: WM_SETICON takes a system icon handle, not a pointer into our memory.
            // The guard owns this icon until the game exits; a hung window has a bounded wait.
            unsafe {
                SendMessageTimeoutW(
                    window,
                    WM_SETICON,
                    WPARAM(kind),
                    LPARAM(search.icon.0 as isize),
                    SMTO_ABORTIFHUNG,
                    200,
                    Some(&mut result),
                );
            }
        }
    }
    BOOL(1)
}
impl GameIcon {
    #[allow(unsafe_code)]
    pub fn set(pid: u32, path: &Path) -> Option<Self> {
        if pid == 0 {
            return None;
        }
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: name is a terminated UTF-16 file name, kept alive during LoadImageW.
        let image = unsafe {
            LoadImageW(
                None,
                PCWSTR(name.as_ptr()),
                IMAGE_ICON,
                32,
                32,
                LR_LOADFROMFILE,
            )
        }
        .ok()?;
        let icon = HICON(image.0);
        let game_icon = Self(icon);
        game_icon.apply(pid);
        Some(game_icon)
    }

    #[allow(unsafe_code)]
    pub fn apply(&self, pid: u32) {
        let search = Search { pid, icon: self.0 };
        // SAFETY: search remains live through this synchronous enumeration.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&search as *const Search as isize)) };
    }
}
impl Drop for GameIcon {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: LoadImageW without LR_SHARED transfers ownership, released exactly once.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}
