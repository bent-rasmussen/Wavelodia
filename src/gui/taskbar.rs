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
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
}

/// `scale` is 1.5 on a screen at 150 %.
pub fn icons(window: &impl HasWindowHandle, scale: f32) {
    let Ok(RawWindowHandle::Win32(window)) = window.window_handle().map(|w| w.as_raw()) else { return };
    let window = window.hwnd.get() as *mut c_void;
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
