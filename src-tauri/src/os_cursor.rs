// Safe cross-platform OS cursor hiding & restoration when Laser Dot or Yarn Ball cursor is active.
// - Never hides OCR_CROSS (crosshair) so screenshot tools & graphics apps always keep a usable crosshair!
// - Automatically temporarily restores all OS cursors while Windows Snipping Tool / ScreenClippingHost is active,
//   and on the secure desktop (UAC prompts, sign-in screen, Ctrl+Alt+Del) where our own pointer can't be drawn.

use std::sync::atomic::{AtomicBool, Ordering};

static OS_CURSOR_HIDDEN: AtomicBool = AtomicBool::new(false);
static TEMP_SUSPENDED: AtomicBool = AtomicBool::new(false);
static WANTED_HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn set_os_cursor_hidden(hide: bool) {
    WANTED_HIDDEN.store(hide, Ordering::SeqCst);
    apply_cursor_state();
}

pub fn set_temp_suspended(suspended: bool) {
    let prev = TEMP_SUSPENDED.swap(suspended, Ordering::SeqCst);
    if prev != suspended {
        apply_cursor_state();
    }
}

pub fn restore_os_cursor() {
    WANTED_HIDDEN.store(false, Ordering::SeqCst);
    if OS_CURSOR_HIDDEN.swap(false, Ordering::SeqCst) {
        restore_platform_cursor();
    }
}

fn apply_cursor_state() {
    let should_hide = WANTED_HIDDEN.load(Ordering::SeqCst) && !TEMP_SUSPENDED.load(Ordering::SeqCst);
    let prev = OS_CURSOR_HIDDEN.swap(should_hide, Ordering::SeqCst);
    if prev == should_hide {
        return;
    }
    if should_hide {
        #[cfg(windows)]
        crate::cursor_guard::start();
        hide_platform_cursor();
    } else {
        restore_platform_cursor();
    }
}

#[cfg(windows)]
fn hide_platform_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateCursor, SetSystemCursor};

    // 32x32 completely transparent cursor masks (AND = all 1s, XOR = all 0s)
    const AND_MASK: [u8; 128] = [0xFF; 128];
    const XOR_MASK: [u8; 128] = [0x00; 128];

    // Standard Windows OCR_* system cursor IDs — intentionally EXCLUDES OCR_CROSS (32515)
    // so screenshot tools (Win+Shift+S), design tools, and precision selectors keep a crisp crosshair!
    const CURSOR_IDS: &[u32] = &[
        32512, // OCR_NORMAL (Arrow)
        32513, // OCR_IBEAM (Text)
        32514, // OCR_WAIT
        32516, // OCR_UP
        32642, // OCR_SIZENWSE
        32643, // OCR_SIZENESW
        32644, // OCR_SIZEWE
        32645, // OCR_SIZENS
        32646, // OCR_SIZEALL
        32648, // OCR_NO
        32649, // OCR_HAND (Pointer link)
        32650, // OCR_APPSTARTING
    ];

    unsafe {
        for &id in CURSOR_IDS {
            let hcur = CreateCursor(
                std::ptr::null_mut(),
                0,
                0,
                32,
                32,
                AND_MASK.as_ptr() as *const _,
                XOR_MASK.as_ptr() as *const _,
            );
            if !hcur.is_null() {
                SetSystemCursor(hcur, id);
            }
        }
    }
}

#[cfg(windows)]
pub fn restore_platform_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_SETCURSORS};
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

#[cfg(target_os = "macos")]
fn hide_platform_cursor() {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayHideCursor(display: u32) -> i32;
    }
    unsafe {
        CGDisplayHideCursor(CGMainDisplayID());
    }
}

#[cfg(target_os = "macos")]
fn restore_platform_cursor() {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayShowCursor(display: u32) -> i32;
    }
    unsafe {
        CGDisplayShowCursor(CGMainDisplayID());
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn hide_platform_cursor() {}

#[cfg(not(any(windows, target_os = "macos")))]
fn restore_platform_cursor() {}
