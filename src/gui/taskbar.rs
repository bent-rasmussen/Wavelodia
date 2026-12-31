//! Windows gets one icon from eframe and scales it for the taskbar, which blurs it. The program file has one for each
//! size, so here the window gets those that fit the screen it is on.
use eframe::egui::Color32;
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
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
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
    let (Some(owner), Some(found)) = (handle(to), called(title)) else { return false };
    if found == owner {
        return false;
    }
    // SAFETY: both are open as long as eframe shows them.
    unsafe {
        const OWNER: i32 = -8;
        SetWindowLongPtrW(found, OWNER, owner as isize);
        SetActiveWindow(found);
    }
    give(found, scale);
    true
}

/// The window of ours that has this title.
fn called(title: &str) -> Option<*mut c_void> {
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
    let mut wanted = Wanted { title: title.encode_utf16().take(511).collect(), found: null_mut() };
    // SAFETY: only windows of this thread are looked at, and `wanted` is here until that is done.
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), each, &raw mut wanted as isize);
    }
    (!wanted.found.is_null()).then_some(wanted.found)
}

/// `scale` is 1.5 on a screen at 150 %.
pub fn icons(window: &impl HasWindowHandle, scale: f32) {
    if let Some(window) = handle(window) {
        give(window, scale);
    }
}

/// Gives a window without a frame round corners and a shadow, as those with one have. Windows 10 has none for any window.
pub fn rounded(window: &impl HasWindowHandle, round: bool) {
    const CORNERS: u32 = 33;
    if let Some(window) = handle(window) {
        tell(window, CORNERS, if round { 2 } else { 0 });
    }
}

/// Gives the title bar the colours of the theme: itself and its letters. Without any it is as Windows has it. Windows 10 keeps its own.
pub fn titled(window: &impl HasWindowHandle, inks: Option<[Color32; 2]>) {
    if let Some(window) = handle(window) {
        paint(window, inks);
    }
}

/// The same for the window with this title. Tells whether there is one.
pub fn titled_too(title: &str, inks: Option<[Color32; 2]>) -> bool {
    called(title).map(|w| paint(w, inks)).is_some()
}

fn paint(window: *mut c_void, inks: Option<[Color32; 2]>) {
    const PLACES: [u32; 2] = [35, 36];
    const USUAL: u32 = u32::MAX;
    for (i, place) in PLACES.into_iter().enumerate() {
        tell(window, place, inks.map_or(USUAL, |inks| u32::from_le_bytes([inks[i].r(), inks[i].g(), inks[i].b(), 0])));
    }
}

/// Tells the part of Windows that draws the frames something about one of them.
fn tell(window: *mut c_void, what: u32, how: u32) {
    type Set = unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32) -> i32;
    let library: Vec<u16> = "dwmapi.dll\0".encode_utf16().collect();
    // SAFETY: the function has had this form since Windows Vista, and one that does not know the number says so and does nothing.
    // The library belongs to Windows and is in use already. It is asked for by name because not every linker here knows it.
    unsafe {
        let module = LoadLibraryW(library.as_ptr());
        let set = if module.is_null() { null() } else { GetProcAddress(module, c"DwmSetWindowAttribute".as_ptr().cast()) };
        if !set.is_null() {
            std::mem::transmute::<*const c_void, Set>(set)(window, what, (&raw const how).cast(), 4);
        }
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
