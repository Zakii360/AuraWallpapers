use winit::window::Window;

#[cfg(target_os = "linux")]
pub fn attach_wallpaper(window: &Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::process::Command;

    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|value| value.eq_ignore_ascii_case("wayland"))
    {
        eprintln!("Aura: Wayland does not expose a portable desktop-layer API; this window cannot be pinned below desktop icons.");
        return false;
    }

    let Ok(handle) = window.window_handle() else { return false };
    let id = match handle.as_raw() {
        RawWindowHandle::Xlib(raw) => raw.window,
        RawWindowHandle::Xcb(raw) => raw.window.get() as u64,
        _ => return false,
    };

    Command::new("wmctrl")
        .args(["-i", "-r", &format!("0x{id:x}"), "-b", "add,below,sticky,skip_taskbar,skip_pager"])
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "windows")]
pub fn attach_wallpaper(window: &Window) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ptr::null_mut;
    use windows_sys::Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, SendMessageTimeoutW,
            SetParent, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SMTO_NORMAL,
            SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOZORDER, SWP_NOSIZE, WS_CHILD, WS_POPUP,
        },
    };

    unsafe extern "system" fn find_worker(top: HWND, data: LPARAM) -> BOOL {
        let shell_view = FindWindowExW(top, null_mut(), wide("SHELLDLL_DefView").as_ptr(), null_mut());
        if !shell_view.is_null() {
            let worker = FindWindowExW(null_mut(), top, wide("WorkerW").as_ptr(), null_mut());
            if !worker.is_null() { *(data as *mut HWND) = worker; }
        }
        1
    }

    let Ok(handle) = window.window_handle() else { return false };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else { return false };
    let hwnd = raw.hwnd.get() as HWND;

    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null_mut());
        if progman.is_null() { return false; }
        let mut result: usize = 0;
        SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut result);
        let mut worker: HWND = null_mut();
        EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        if worker.is_null() { return false; }

        SetParent(hwnd, worker);
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        SetWindowLongPtrW(hwnd, GWL_STYLE, ((style & !WS_POPUP) | WS_CHILD) as isize);
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
    }
    true
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn attach_wallpaper(_window: &Window) -> bool { false }

#[cfg(target_os = "windows")]
fn wide(value: &str) -> Vec<u16> { value.encode_utf16().chain(std::iter::once(0)).collect() }
