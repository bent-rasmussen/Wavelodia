//! Windows gets one icon from eframe and scales it for the taskbar, which blurs it. The program file has one for each
//! size, so here the window gets those that fit the screen it is on.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

#[link(name = "user32")]
unsafe extern "system" {
    fn LoadImageW(module: *mut c_void, name: *const u16, kind: u32, width: i32, height: i32, how: u32) -> *mut c_void;
    fn SendMessageW(window: *mut c_void, message: u32, which: usize, icon: isize) -> isize;
    fn DestroyIcon(icon: *mut c_void) -> i32;
    fn EnumThreadWindows(thread: u32, each: extern "system" fn(*mut c_void, isize) -> i32, with: isize) -> i32;
    fn GetWindowTextW(window: *mut c_void, text: *mut u16, room: i32) -> i32;
    fn SetWindowLongPtrW(window: *mut c_void, which: i32, value: isize) -> isize;
    fn SetActiveWindow(window: *mut c_void) -> *mut c_void;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetCurrentThreadId() -> u32;
}

fn handle(window: &impl HasWindowHandle) -> Option<*mut c_void> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get() as *mut c_void),
        _ => None,
    }
}

/// Lets another window of ours, which has this title, belong to the main one: it stays in front of it, and comes and goes with
/// it. It gets its icons as well, and the keys, unless somebody has gone to another program meanwhile. Tells whether there was
/// one. eframe has no word for that.
pub fn belongs(title: &str, to: &impl HasWindowHandle, scale: f32) -> bool {
    struct Wanted {
        title: Vec<u16>,
        found: *mut c_void,
    }
    extern "system" fn each(window: *mut c_void, wanted: isize) -> i32 {
        let mut text = [0u16; 512];
        // SAFETY: `wanted` is what is given below, which waits for this, and the text has as much room as is said.
        unsafe {
            let wanted = &mut *(wanted as *mut Wanted);
            let long = GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32);
            if text[..long.max(0) as usize] == wanted.title[..] {
                wanted.found = window;
            }
            i32::from(wanted.found.is_null())
        }
    }
    let Some(owner) = handle(to) else { return false };
    let mut wanted = Wanted { title: title.encode_utf16().take(511).collect(), found: null_mut() };
    // SAFETY: only windows of this thread are looked at, and both are open as long as eframe shows them.
    unsafe {
        const OWNER: i32 = -8;
        EnumThreadWindows(GetCurrentThreadId(), each, &raw mut wanted as isize);
        if wanted.found.is_null() || wanted.found == owner {
            return false;
        }
        SetWindowLongPtrW(wanted.found, OWNER, owner as isize);
        SetActiveWindow(wanted.found);
    }
    give(wanted.found, scale);
    true
}

/// `scale` is 1.5 on a screen at 150 %.
pub fn icons(window: &impl HasWindowHandle, scale: f32) {
    if let Some(window) = handle(window) {
        give(window, scale);
    }
}

fn give(window: *mut c_void, scale: f32) {
    // The title's is 16 wide at 100 %, and the taskbar's 24.
    for (which, size) in [(0, 16.0), (1, 24.0)] {
        let size = (size * scale).round() as i32;
        // SAFETY: the window is open as long as eframe shows it, number 1 is the icon that `build.rs` puts into the
        // program, and only an icon that this function loaded earlier comes back from the window.
        unsafe {
            const ICON: u32 = 1;
            const SET_ICON: u32 = 0x80;
            let icon = LoadImageW(GetModuleHandleW(null()), null::<u16>().wrapping_byte_add(1), ICON, size, size, 0);
            if icon != null_mut() {
                let before = SendMessageW(window, SET_ICON, which, icon as isize);
                if before != 0 {
                    DestroyIcon(before as *mut c_void);
                }
            }
        }
    }
}
