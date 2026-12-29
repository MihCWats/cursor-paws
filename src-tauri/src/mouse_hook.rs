// Zero-lag cross-platform global OS monitor:
// - Windows: GetCursorPos + GetAsyncKeyState (clicks, hold-and-drag) every 7 ms while the mouse is in use and
//   25 times a second at rest, woken by the first movement through a lock-free WH_MOUSE_LL hook that also counts the wheel.
//   Plus the shape Windows would show, Snipping Tool cursor safety and HWND_TOPMOST re-assertion.
//   It also notices that someone types, only from when Windows last had any input. Which keys is never looked at.
// - macOS: CoreGraphics CGEventGetLocation + CGEventSourceButtonState at a similar pace (zero Accessibility prompts!).
//   Typing shows in how many keys were pressed so far, again without which ones.

use serde::Serialize;
use tauri::AppHandle;
#[cfg(not(windows))]
use tauri::Emitter;

/// Notices that you are typing, so the pet can fade and leave the text readable. It takes about three keys in a row, so that
/// a shortcut doesn't count, and it is over 3 seconds after the last one or as soon as you use the mouse.
#[cfg(any(windows, target_os = "macos"))]
struct TypingWatch {
    typing: bool,
    in_a_row: u32, // keys going down or up, so two for each
    last_key: std::time::Instant,
    moved: f64, // how far the mouse has moved since the last key. A small bump of the desk isn't using it
}

#[cfg(any(windows, target_os = "macos"))]
impl TypingWatch {
    fn new() -> Self {
        Self { typing: false, in_a_row: 0, last_key: std::time::Instant::now(), moved: 0.0 }
    }

    fn key(&mut self, times: u32) {
        self.in_a_row = if self.last_key.elapsed().as_millis() < 1000 { self.in_a_row.saturating_add(times) } else { times };
        self.last_key = std::time::Instant::now();
        self.moved = 0.0;
    }

    /// Whether you are typing, if that has just changed.
    fn update(&mut self, mouse_used: bool) -> Option<bool> {
        if mouse_used || self.moved > 12.0 || self.last_key.elapsed().as_millis() > 3000 {
            self.in_a_row = 0;
        }
        let typing = self.in_a_row >= 6 || self.typing && self.in_a_row > 0;
        (std::mem::replace(&mut self.typing, typing) != typing).then_some(typing)
    }
}

#[derive(Clone, Serialize)]
pub struct PointerPayload {
    pub x: f64,
    pub y: f64,
    /// When it was here, in ms since the start. Events arrive unevenly, this doesn't.
    pub t: f64,
}

#[derive(Clone, Serialize)]
pub struct ClickPayload {
    pub button: &'static str,
}

#[derive(Clone, Serialize)]
pub struct ScrollPayload {
    pub delta: i32,
}

/// Tells the page what the mouse does. On Windows as a plain message to the page, which takes far less CPU than a
/// Tauri event: that is a script the page has to run, and its result comes all the way back.
#[cfg(windows)]
fn tell<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    use tauri::Manager;
    if !crate::modes::is_compatible() {
        return crate::pet::stage::tell(event, payload);
    }
    let Some(overlay) = app.get_webview_window("overlay") else { return };
    let Ok(message) = serde_json::to_string(&(event, payload)) else { return };
    let _ = overlay.with_webview(move |webview| unsafe {
        if let Ok(page) = webview.controller().CoreWebView2() {
            let _ = page.PostWebMessageAsString(&windows::core::HSTRING::from(message));
        }
    });
}

#[cfg(not(windows))]
fn tell<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    let _ = app.emit_to("overlay", event, payload);
}

#[cfg(windows)]
pub fn start_mouse_hook(app: AppHandle) {
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
    use std::sync::OnceLock;
    use std::thread::Thread;
    use std::time::{Duration, Instant};
    use tauri::{Manager, PhysicalPosition, PhysicalSize};
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetBitmapBits, GetMonitorInfoW, GetObjectW, MonitorFromPoint, BITMAP, HBITMAP, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::StationsAndDesktops::{
        CloseDesktop, GetThreadDesktop, GetUserObjectInformationW, OpenInputDesktop,
        DESKTOP_READOBJECTS, HDESK, UOI_NAME,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetAncestor, GetClassNameW, GetCursorInfo, GetCursorPos,
        GetForegroundWindow, GetGUIThreadInfo, GetIconInfo, GetLayeredWindowAttributes, GetMessageW, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, IsZoomed,
        LoadCursorW, SetForegroundWindow, SetWindowPos, SetWindowsHookExW, TranslateMessage, WindowFromPoint,
        CURSORINFO, CURSOR_SHOWING, GA_ROOT, GUITHREADINFO, GUI_INMENUMODE, GWL_EXSTYLE, GWL_STYLE, GW_HWNDPREV,
        HCURSOR, HHOOK, HWND_TOPMOST, ICONINFO, LWA_ALPHA, MSG, MSLLHOOKSTRUCT, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, WH_MOUSE_LL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WS_CAPTION, WS_EX_LAYERED,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    unsafe fn desktop_name(desktop: HDESK) -> [u16; 64] {
        let mut name = [0u16; 64];
        let size = std::mem::size_of_val(&name) as u32;
        GetUserObjectInformationW(desktop as _, UOI_NAME, name.as_mut_ptr() as _, size, std::ptr::null_mut());
        name
    }

    /// UAC prompts, the sign-in screen and Ctrl+Alt+Del appear on a separate "secure desktop".
    /// None of its windows are visible to us and our overlay can't be drawn there, so the only sign
    /// is that the desktop being shown is no longer ours (opening the secure one is refused).
    unsafe fn is_our_desktop_shown() -> bool {
        let shown = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if shown.is_null() {
            return false;
        }
        let ours = desktop_name(shown) == desktop_name(GetThreadDesktop(GetCurrentThreadId()));
        CloseDesktop(shown);
        ours
    }

    /// Checks whether a window belongs to a Windows 10/11 higher-Z-band Shell/XAML modal host
    /// (OpenWith, Start Menu, Search, Quick Settings, Emoji/Clipboard, Snipping Tool, UAC, etc.)
    /// OR an elevated/protected Admin process whose window Windows renders above normal overlays.
    unsafe fn is_protected_system_overlay_hwnd(hwnd: HWND, self_pid: u32) -> bool {
        if hwnd.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == self_pid {
            return false;
        }

        let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc_handle.is_null() {
            // Access denied on PROCESS_QUERY_LIMITED_INFORMATION indicates an elevated/protected
            // Windows or Administrator process (e.g. UAC, elevated Task Manager, protected Shell UI).
            return true;
        }

        let mut path_buf = [0u16; 260];
        let mut len: u32 = path_buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc_handle, 0, path_buf.as_mut_ptr(), &mut len);
        CloseHandle(proc_handle);

        if ok != 0 && len > 0 {
            let full = String::from_utf16_lossy(&path_buf[..len as usize]).to_lowercase();
            let exe = full.rsplit('\\').next().unwrap_or("");
            const SHELL_OVERLAY_EXES: &[&str] = &[
                "openwith.exe",
                "screenclippinghost.exe",
                "snippingtool.exe",
                "startmenuexperiencehost.exe",
                "shellexperiencehost.exe",
                "shellhost.exe",
                "searchhost.exe",
                "searchapp.exe",
                "textinputhost.exe",
                "pickerhost.exe",
                "credentialuibroker.exe",
                "consent.exe",
                "lockapp.exe",
            ];
            if SHELL_OVERLAY_EXES.contains(&exe) {
                return true;
            }
        }
        false
    }

    type GetWindowBandFn = unsafe extern "system" fn(HWND, *mut u32) -> i32;

    /// Windows sorts windows into layers ("bands"), and one in a higher layer covers ours however often we raise it.
    /// Ordinary windows, always-on-top ones included, are in layer 1. Taskbar previews, Task View and the like are above.
    /// `GetWindowBand` is not documented, so it is looked up while running and nothing breaks if it ever goes away.
    unsafe fn is_in_higher_layer(hwnd: HWND) -> bool {
        static LOOKUP: OnceLock<Option<GetWindowBandFn>> = OnceLock::new();
        let lookup = LOOKUP.get_or_init(|| {
            let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
            let address = GetProcAddress(GetModuleHandleW(user32.as_ptr()), c"GetWindowBand".as_ptr() as *const u8);
            address.map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, GetWindowBandFn>(f))
        });
        let mut band = 0;
        matches!(lookup, Some(get_band) if get_band(hwnd, &mut band) != 0 && band > 1)
    }

    /// Walks UP the Win32 Z-order from our `overlay_hwnd` (`GW_HWNDPREV`) to detect if ANY
    /// visible, uncloaked, non-click-through window sits physically ON TOP of our overlay under
    /// the cursor (e.g. Windows 11 "Open with -> Choose another app" / OpenWith.exe, Start Menu,
    /// Quick Settings, Emoji Picker, Snipping Tool, UAC, Task Manager / elevated apps, tray menus).
    unsafe fn is_cursor_occluded_by_higher_window(overlay_hwnd: HWND, pt: POINT, self_pid: u32) -> bool {
        let mut cur = GetWindow(overlay_hwnd, GW_HWNDPREV);
        let mut steps = 0_u32;
        while !cur.is_null() && steps < 64 {
            steps += 1;
            if IsWindowVisible(cur) != 0 {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(cur, &mut pid);
                if pid != self_pid {
                    let mut cloaked: u32 = 0;
                    let _ = DwmGetWindowAttribute(
                        cur,
                        DWMWA_CLOAKED as u32,
                        &mut cloaked as *mut u32 as *mut std::ffi::c_void,
                        std::mem::size_of::<u32>() as u32,
                    );
                    if cloaked == 0 {
                        let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE);
                        let is_click_through = (ex & WS_EX_TRANSPARENT as isize) != 0
                            && (ex & WS_EX_LAYERED as isize) != 0;
                        let mut fully_transparent = false;
                        if (ex & WS_EX_LAYERED as isize) != 0 {
                            let mut alpha: u8 = 255;
                            let mut flags: u32 = 0;
                            if GetLayeredWindowAttributes(cur, std::ptr::null_mut(), &mut alpha, &mut flags) != 0
                                && (flags & LWA_ALPHA) != 0
                                && alpha < 8
                            {
                                fully_transparent = true;
                            }
                        }

                        if !is_click_through && !fully_transparent {
                            let mut rc: RECT = std::mem::zeroed();
                            if GetWindowRect(cur, &mut rc) != 0 {
                                let w = rc.right - rc.left;
                                let h = rc.bottom - rc.top;
                                if w > 4
                                    && h > 4
                                    && pt.x >= rc.left
                                    && pt.x < rc.right
                                    && pt.y >= rc.top
                                    && pt.y < rc.bottom
                                {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
            cur = GetWindow(cur, GW_HWNDPREV);
        }
        false
    }

    /// To open its tray menu, an app takes the keyboard with a window nobody sees. Returns that app, and whether the menu
    /// is still open.
    unsafe fn tray_menu() -> Option<(u32, bool)> {
        let front = GetForegroundWindow();
        if front.is_null() || IsWindowVisible(front) != 0 {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(front, &mut pid);
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        (GetGUIThreadInfo(thread, &mut info) != 0).then_some((pid, info.flags & GUI_INMENUMODE != 0))
    }

    unsafe fn is_tray_menu_open() -> bool {
        tray_menu().is_some_and(|(_, open)| open)
    }

    /// Gives the keyboard to a window that covers the screen on top of everything, like a screenshot tool.
    unsafe fn pass_on_keyboard(pt: POINT, screen: (i32, i32, i32, i32)) {
        let cover = GetAncestor(WindowFromPoint(pt), GA_ROOT);
        let on_top = !cover.is_null() && GetWindowLongPtrW(cover, GWL_EXSTYLE) & WS_EX_TOPMOST as isize != 0;
        if on_top && is_full_screen(cover, screen) {
            SetForegroundWindow(cover);
        }
    }

    /// Whether a window has the whole screen to itself, like a video or a game. A maximized one still has its title bar.
    unsafe fn is_full_screen(hwnd: HWND, (x, y, w, h): (i32, i32, i32, i32)) -> bool {
        let mut rc: RECT = std::mem::zeroed();
        if hwnd.is_null() || GetWindowRect(hwnd, &mut rc) == 0 {
            return false;
        }
        let has_title_bar = GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CAPTION as isize == WS_CAPTION as isize;
        let covers = rc.left <= x && rc.top <= y && rc.right >= x + w && rc.bottom >= y + h;
        covers && !(has_title_bar && IsZoomed(hwnd) != 0)
    }

    /// Our own pointer is drawn where Windows would show one of these. We make them see-through (see os_cursor.rs).
    const SHAPES: &[(usize, &str)] = &[
        (32512, "arrow"),
        (32513, "text"),
        (32649, "link"),
        (32644, "ew"),
        (32645, "ns"),
        (32642, "nwse"),
        (32643, "nesw"),
        (32646, "move"),
        (32648, "no"),
        (32514, "busy"),
        (32650, "busy"),
        (32516, "arrow"),
    ];

    unsafe fn bitmap_bits(bitmap: HBITMAP) -> Vec<u8> {
        let mut info: BITMAP = std::mem::zeroed();
        if GetObjectW(bitmap, std::mem::size_of::<BITMAP>() as i32, &mut info as *mut BITMAP as _) == 0 {
            return Vec::new();
        }
        let mut bits = vec![0u8; (info.bmWidthBytes * info.bmHeight).max(0) as usize];
        let read = GetBitmapBits(bitmap, bits.len() as i32, bits.as_mut_ptr() as _).max(0) as usize;
        bits.truncate(read);
        bits
    }

    /// The name of a pointer that isn't one of the above, and whether it is blank. An app may hide the pointer with a
    /// blank one, but it may also have copied one of ours. So when a black and white one is blank, ours stays.
    unsafe fn name_other(cursor: HCURSOR) -> (&'static str, bool) {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(cursor, &mut info) == 0 {
            return ("arrow", false);
        }
        let mask = bitmap_bits(info.hbmMask);
        DeleteObject(info.hbmMask);
        if !info.hbmColor.is_null() {
            let color = bitmap_bits(info.hbmColor);
            DeleteObject(info.hbmColor);
            return ("own", mask.iter().all(|b| *b == 0xFF) && color.iter().all(|b| *b == 0));
        }
        // Black and white: the upper half masks (1 = see-through), the lower half inverts (0 = nothing)
        let (mask, invert) = mask.split_at(mask.len() / 2);
        let blank = mask.iter().all(|b| *b == 0xFF) && invert.iter().all(|b| *b == 0);
        (if blank { "arrow" } else { "own" }, blank)
    }

    /// What Windows would show right now: one of `SHAPES`, "own" when the app brings its own pointer (that one is still
    /// visible, so ours isn't needed), or "none" when the app hides it, like a video player does. And whether it is blank.
    unsafe fn pointer_shape(last: &mut (HCURSOR, (&'static str, bool))) -> (&'static str, bool) {
        let mut info: CURSORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut info) == 0 {
            return ("arrow", false);
        }
        if info.flags & CURSOR_SHOWING == 0 || info.hCursor.is_null() {
            return ("none", false);
        }
        if info.hCursor != last.0 {
            let standard = |id: usize| LoadCursorW(std::ptr::null_mut(), id as *const u16);
            let known = SHAPES.iter().find(|(id, _)| standard(*id) == info.hCursor).map(|(_, name)| (*name, false));
            *last = (info.hCursor, known.unwrap_or_else(|| name_other(info.hCursor)));
        }
        last.1
    }

    /// When Windows last had any input, mouse or keyboard, in its own milliseconds.
    unsafe fn last_input() -> u32 {
        let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        GetLastInputInfo(&mut info);
        info.dwTime
    }

    static SCROLL_ACCUM: AtomicI32 = AtomicI32::new(0);
    static LAST_MOUSE_INPUT: AtomicU32 = AtomicU32::new(0); // on the same clock as `last_input`
    static POLLER: OnceLock<Thread> = OnceLock::new();
    static NAPPING: AtomicBool = AtomicBool::new(false);

    // Ultra-tiny lock-free hook: counts the wheel and wakes the thread below. Zero IPC, zero allocations.
    unsafe extern "system" fn mouse_hook_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            LAST_MOUSE_INPUT.store(info.time, Ordering::Relaxed);
            if wparam as u32 == WM_MOUSEWHEEL {
                let delta = ((info.mouseData >> 16) as i16) as i32;
                SCROLL_ACCUM.fetch_add(delta, Ordering::Relaxed);
            } else if wparam as u32 == WM_MOUSEMOVE && !crate::modes::is_compatible() {
                crate::pet::stage::moved(info.pt.x, info.pt.y);
            }
        }
        if NAPPING.swap(false, Ordering::Relaxed) {
            if let Some(poller) = POLLER.get() {
                poller.unpark();
            }
        }
        CallNextHookEx(std::ptr::null_mut() as HHOOK, code, wparam, lparam)
    }

    std::thread::spawn(move || unsafe {
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), std::ptr::null_mut(), 0);
        if hook.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });

    // Adaptive low-CPU polling thread: pointer, clicks, drag, scroll & topmost/screenshot safety
    std::thread::spawn(move || {
        let mut prev_x = i32::MIN;
        let mut prev_y = i32::MIN;
        let mut prev_l = false;
        let mut prev_r = false;
        let mut prev_m = false;

        let mut down_x = 0;
        let mut down_y = 0;
        let mut is_dragging = false;

        let _ = POLLER.set(std::thread::current());
        let start = Instant::now();
        let mut last_activity = Instant::now();
        let mut last_check = Instant::now();
        let mut last_raise = Instant::now();
        let mut above = (std::ptr::null_mut(), 0); // the window above ours, and how often going up didn't get us past it
        let mut covered_since: Option<Instant> = None;
        let mut last_cursor = (std::ptr::null_mut(), ("arrow", false));
        let mut shape = "arrow";
        let mut in_tray_menu = false;
        // A full-screen video or game that hides the pointer has the screen to itself: the pet leaves until that is over, or
        // until you really use the mouse. Players show the pointer whenever you pause, skip or bump the mouse
        let mut pet_away = false;
        let mut away_since: Option<Instant> = None; // when that was about to change
        let mut moved_since_away = 0.0_f64; // pixels the mouse has travelled since the pointer showed again. One screen width brings it back
        let mut typing = TypingWatch::new();
        let mut seen_input = unsafe { last_input() };

        // Track active monitor bounds so the single lightweight overlay follows you across ALL monitors!
        let mut cur_mon = (0_i32, 0_i32, 1920_i32, 1080_i32);
        unsafe {
            let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_null() {
                let mut mi: MONITORINFO = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut mi) != 0 {
                    let rc: RECT = mi.rcMonitor;
                    cur_mon = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
                }
            }
        }

        loop {
            let mut had_activity = false;
            unsafe {
                let mut pt = POINT { x: 0, y: 0 };
                let t = start.elapsed().as_secs_f64() * 1000.0;
                if GetCursorPos(&mut pt) != 0 && (pt.x != prev_x || pt.y != prev_y) {
                    if prev_x != i32::MIN {
                        let moved = ((pt.x - prev_x) as f64).hypot((pt.y - prev_y) as f64);
                        typing.moved += moved;
                        if pet_away {
                            moved_since_away += moved;
                        }
                    }
                    prev_x = pt.x;
                    prev_y = pt.y;
                    had_activity = true;

                    // Multi-monitor check: if cursor crossed onto another monitor, smoothly move overlay there!
                    if pt.x < cur_mon.0
                        || pt.x >= cur_mon.0 + cur_mon.2
                        || pt.y < cur_mon.1
                        || pt.y >= cur_mon.1 + cur_mon.3
                    {
                        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                        if !hmon.is_null() {
                            let mut mi: MONITORINFO = std::mem::zeroed();
                            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                                let rc: RECT = mi.rcMonitor;
                                let next_mon = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
                                if next_mon != cur_mon && next_mon.2 > 0 && next_mon.3 > 0 {
                                    cur_mon = next_mon;
                                    if let Some(overlay) = app.get_webview_window("overlay") {
                                        let _ = overlay.set_position(PhysicalPosition::new(cur_mon.0, cur_mon.1));
                                        let _ = overlay.set_size(PhysicalSize::new(cur_mon.2 as u32, cur_mon.3 as u32));
                                    }
                                    tell(&app, "pet-monitor-changed",
                                        PointerPayload {
                                            x: (pt.x - cur_mon.0) as f64,
                                            y: (pt.y - cur_mon.1) as f64,
                                            t,
                                        },
                                    );
                                }
                            }
                        }
                    }

                    tell(&app, "pet-pointer",
                        PointerPayload {
                            x: (pt.x - cur_mon.0) as f64,
                            y: (pt.y - cur_mon.1) as f64,
                            t,
                        },
                    );
                }

                let l = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
                let r = (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
                let m = (GetAsyncKeyState(VK_MBUTTON as i32) as u16 & 0x8000) != 0;

                if l && !prev_l {
                    had_activity = true;
                    down_x = prev_x;
                    down_y = prev_y;
                    tell(&app, "pet-click", ClickPayload { button: "left" });
                }
                if l && !is_dragging && ((prev_x - down_x).abs() > 10 || (prev_y - down_y).abs() > 10) {
                    is_dragging = true;
                    tell(&app, "pet-drag", true);
                }
                if !l && is_dragging {
                    is_dragging = false;
                    tell(&app, "pet-drag", false);
                }

                if r && !prev_r {
                    had_activity = true;
                    tell(&app, "pet-click", ClickPayload { button: "right" });
                }
                if m && !prev_m {
                    had_activity = true;
                    tell(&app, "pet-click", ClickPayload { button: "middle" });
                }
                if (l, r, m) != (prev_l, prev_r, prev_m) {
                    had_activity = true;
                    tell(&app, "pet-held", l || r || m);
                }
                prev_l = l;
                prev_r = r;
                prev_m = m;

                let (named, blank) = pointer_shape(&mut last_cursor);
                // Apps hide the pointer while you type. One that shows it again though the mouse hasn't moved was
                // only nudged by the pet's window, see `Layer::new`
                let still_typing = shape == "none" && typing.in_a_row > 0 && typing.moved == 0.0 && !crate::modes::is_compatible();
                let next_shape = match named {
                    _ if in_tray_menu => "own",
                    _ if blank && pet_away || still_typing => "none",
                    _ => named,
                };
                if next_shape != shape {
                    shape = next_shape;
                    tell(&app, "pet-shape", shape);
                }

                // Re-assert overlay at top of HWND_TOPMOST every ~120ms, and check every ~40ms whether
                // a higher-Z-band Windows shell/elevated overlay (OpenWith, Start Menu, Snipping Tool,
                // Task Manager, tray flyout, etc.) is sitting on top of our overlay under the cursor!
                // Half as often while the mouse rests.
                let resting = if last_activity.elapsed() > Duration::from_millis(1500) { 2 } else { 1 };
                let windows = crate::modes::windows();

                if let Some((pet, pointer)) = windows.filter(|_| last_raise.elapsed() >= Duration::from_millis(118 * resting)) {
                    // Without the page the pointer has a window of its own, which goes up with the pet's and stays above.
                    // Those two only go up when something is above them, since that too nudges the app under the mouse. What
                    // is still there after two tries stays there; after one it may have opened just then
                    let next = GetWindow(pointer, GW_HWNDPREV);
                    let covered = !next.is_null() && (next != above.0 || above.1 < 2);
                    covered_since = covered.then(|| covered_since.unwrap_or_else(Instant::now));
                    // An open tray menu covers the pet, like everything else that opens from the taskbar. It takes a moment
                    // to count as open
                    let due = pet == pointer || covered_since.is_some_and(|since| since.elapsed() >= Duration::from_millis(60));
                    if due && !is_tray_menu_open() {
                        last_raise = Instant::now();
                        covered_since = None;
                        let alone = if pet == pointer { SWP_NOOWNERZORDER } else { 0 };
                        SetWindowPos(
                            pet,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | alone,
                        );
                        let next = GetWindow(pointer, GW_HWNDPREV);
                        above = (next, if next == above.0 { above.1 + 1 } else { 1 });
                    }
                }

                if last_check.elapsed() >= Duration::from_millis(38 * resting) {
                    last_check = Instant::now();
                    let self_pid = std::process::id();
                    let cur_pt = POINT { x: prev_x, y: prev_y };
                    // Tray menus get the normal pointer, like everything else that opens from the taskbar
                    in_tray_menu = is_tray_menu_open();
                    let mut need_real_cursor = !is_our_desktop_shown() || windows.is_none() || in_tray_menu;
                    if let Some((_, pointer)) = windows {
                        need_real_cursor = need_real_cursor
                            || (prev_x != i32::MIN && is_cursor_occluded_by_higher_window(pointer, cur_pt, self_pid));
                    }

                    // Also check foreground window & window directly under cursor for Windows 10/11
                    // higher-Z-band Shell modals (OpenWith.exe, Start Menu, Search, Quick Settings,
                    // Snipping Tool, Emoji/Clipboard, UAC, elevated Admin apps) which GW_HWNDPREV
                    // cannot always traverse across ZBID bands!
                    if !need_real_cursor {
                        let fg_hwnd = GetForegroundWindow();
                        if is_protected_system_overlay_hwnd(fg_hwnd, self_pid) {
                            need_real_cursor = true;
                        } else if prev_x != i32::MIN {
                            let hit = WindowFromPoint(cur_pt);
                            if !hit.is_null() {
                                let root = GetAncestor(hit, GA_ROOT);
                                if is_in_higher_layer(root) || is_protected_system_overlay_hwnd(root, self_pid) {
                                    need_real_cursor = true;
                                }
                            }
                        }

                        if !need_real_cursor && !fg_hwnd.is_null() {
                            let mut title_buf = [0u16; 128];
                            let tlen = GetWindowTextW(fg_hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                            let title = if tlen > 0 {
                                String::from_utf16_lossy(&title_buf[..tlen as usize]).to_lowercase()
                            } else {
                                String::new()
                            };
                            let mut cls_buf = [0u16; 128];
                            let clen = GetClassNameW(fg_hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
                            let cls = if clen > 0 {
                                String::from_utf16_lossy(&cls_buf[..clen as usize]).to_lowercase()
                            } else {
                                String::new()
                            };
                            need_real_cursor = title.contains("snipping")
                                || title.contains("screen clipping")
                                || title.contains("open with")
                                || cls.contains("snipping")
                                || cls.contains("open with")
                                || (cls.contains("xaml") && title.contains("capture"));
                        }
                    }

                    crate::os_cursor::set_temp_suspended(need_real_cursor);
                    // Our menu has closed but kept the keyboard. A screenshot tool that opened over it isn't allowed to take
                    // it, so Esc wouldn't cancel the screenshot
                    if tray_menu() == Some((self_pid, false)) {
                        pass_on_keyboard(cur_pt, cur_mon);
                    }

                    let hidden = shape == "none" && !blank || blank && last_activity.elapsed() > Duration::from_millis(2500);
                    if hidden {
                        moved_since_away = 0.0;
                    }
                    let full_screen = (hidden || pet_away) && is_full_screen(GetAncestor(WindowFromPoint(cur_pt), GA_ROOT), cur_mon);
                    let away = full_screen && (hidden || pet_away && moved_since_away < cur_mon.2 as f64);
                    if away == pet_away {
                        away_since = None;
                    } else if away_since.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(if away { 400 } else { 200 }) {
                        pet_away = away;
                        away_since = None;
                        tell(&app, "pet-away", pet_away);
                    }
                }
            }

            let scroll = SCROLL_ACCUM.swap(0, Ordering::Relaxed);
            if scroll != 0 {
                had_activity = true;
                tell(&app, "pet-scroll", ScrollPayload { delta: scroll });
            }

            // Input that isn't from the mouse is a key going down or up
            let input = unsafe { last_input() };
            if input != seen_input {
                seen_input = input;
                let since_mouse = input.wrapping_sub(LAST_MOUSE_INPUT.load(Ordering::Relaxed)) as i32;
                if !had_activity && since_mouse > 30 {
                    typing.key(1);
                }
            }
            if let Some(types) = typing.update(prev_l || prev_r || prev_m || scroll != 0) {
                tell(&app, "pet-typing", types);
            }

            if had_activity {
                last_activity = Instant::now();
            }
            let quiet = last_activity.elapsed();
            if quiet < Duration::from_millis(120) {
                std::thread::sleep(Duration::from_millis(7)); // at least one new position for every frame at 120 Hz
            } else {
                // The hook ends the nap with the first movement or click. The rest is for windows it can't see (admin apps)
                NAPPING.store(true, Ordering::Relaxed);
                std::thread::park_timeout(Duration::from_millis(if quiet > Duration::from_millis(1500) { 40 } else { 20 }));
                if !NAPPING.swap(false, Ordering::Relaxed) {
                    last_activity = Instant::now();
                }
            }
        }
    });
}

#[cfg(target_os = "macos")]
pub fn start_mouse_hook(app: AppHandle) {
    use std::ffi::c_void;
    use std::time::{Duration, Instant};
    use tauri::{Manager, PhysicalPosition, PhysicalSize};

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *const c_void) -> CGPoint;
        fn CFRelease(cf: *const c_void);
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
        fn CGEventSourceCounterForEventType(state_id: i32, event_type: u32) -> u32;
    }

    const COMBINED_SESSION: i32 = 0;
    const KEY_DOWN: u32 = 10;
    const SCROLL_WHEEL: u32 = 22;

    std::thread::spawn(move || {
        let mut prev_l = false;
        let mut prev_r = false;
        let mut prev_m = false;
        let mut prev_x = -1.0_f64;
        let mut prev_y = -1.0_f64;
        let mut down_x = 0.0_f64;
        let mut down_y = 0.0_f64;
        let mut is_dragging = false;
        let mut cur_mon = (0.0_f64, 0.0_f64, 1920.0_f64, 1080.0_f64);
        let start = Instant::now();
        let mut last_activity = Instant::now();
        let mut typing = TypingWatch::new();
        let count = |event_type| unsafe { CGEventSourceCounterForEventType(COMBINED_SESSION, event_type) };
        let mut keys = count(KEY_DOWN);
        let mut scrolls = count(SCROLL_WHEEL);

        if let Some(overlay) = app.get_webview_window("overlay") {
            if let Ok(Some(m)) = overlay.primary_monitor() {
                let sf = m.scale_factor().max(1.0);
                let pos = m.position();
                let sz = m.size();
                cur_mon = (pos.x as f64 / sf, pos.y as f64 / sf, sz.width as f64 / sf, sz.height as f64 / sf);
            }
        }

        loop {
            unsafe {
                let t = start.elapsed().as_secs_f64() * 1000.0;
                let ev = CGEventCreate(std::ptr::null());
                if !ev.is_null() {
                    let pt = CGEventGetLocation(ev);
                    CFRelease(ev);
                    if (pt.x - prev_x).abs() > 0.5 || (pt.y - prev_y).abs() > 0.5 {
                        typing.moved += (pt.x - prev_x).hypot(pt.y - prev_y);
                        prev_x = pt.x;
                        prev_y = pt.y;
                        last_activity = Instant::now();

                        // Multi-monitor check on macOS
                        if pt.x < cur_mon.0
                            || pt.x >= cur_mon.0 + cur_mon.2
                            || pt.y < cur_mon.1
                            || pt.y >= cur_mon.1 + cur_mon.3
                        {
                            if let Some(overlay) = app.get_webview_window("overlay") {
                                if let Ok(monitors) = overlay.available_monitors() {
                                    for m in monitors {
                                        let sf = m.scale_factor().max(1.0);
                                        let pos = m.position();
                                        let sz = m.size();
                                        let mx = pos.x as f64 / sf;
                                        let my = pos.y as f64 / sf;
                                        let mw = sz.width as f64 / sf;
                                        let mh = sz.height as f64 / sf;
                                        if pt.x >= mx && pt.x < mx + mw && pt.y >= my && pt.y < my + mh {
                                            cur_mon = (mx, my, mw, mh);
                                            let _ = overlay.set_position(PhysicalPosition::new(pos.x, pos.y));
                                            let _ = overlay.set_size(PhysicalSize::new(sz.width, sz.height));
                                            tell(&app, "pet-monitor-changed",
                                                PointerPayload { x: pt.x - cur_mon.0, y: pt.y - cur_mon.1, t },
                                            );
                                            break;
                                        }
                                    }
                                }
                            }
                        }

                        tell(&app, "pet-pointer",
                            PointerPayload { x: pt.x - cur_mon.0, y: pt.y - cur_mon.1, t },
                        );
                    }
                }

                let l = CGEventSourceButtonState(COMBINED_SESSION, 0);
                let r = CGEventSourceButtonState(COMBINED_SESSION, 1);
                let m = CGEventSourceButtonState(COMBINED_SESSION, 2);

                if l && !prev_l {
                    down_x = prev_x;
                    down_y = prev_y;
                    tell(&app, "pet-click", ClickPayload { button: "left" });
                }
                if l && !is_dragging && ((prev_x - down_x).abs() > 10.0 || (prev_y - down_y).abs() > 10.0) {
                    is_dragging = true;
                    tell(&app, "pet-drag", true);
                }
                if !l && is_dragging {
                    is_dragging = false;
                    tell(&app, "pet-drag", false);
                }

                if r && !prev_r {
                    tell(&app, "pet-click", ClickPayload { button: "right" });
                }
                if m && !prev_m {
                    tell(&app, "pet-click", ClickPayload { button: "middle" });
                }
                if (l, r, m) != (prev_l, prev_r, prev_m) {
                    last_activity = Instant::now();
                    tell(&app, "pet-held", l || r || m);
                }
                prev_l = l;
                prev_r = r;
                prev_m = m;
            }

            let keys_now = count(KEY_DOWN);
            let scrolls_now = count(SCROLL_WHEEL);
            if keys_now != keys {
                typing.key(2 * keys_now.wrapping_sub(keys).min(3)); // it counts them going down only
            }
            if let Some(types) = typing.update(prev_l || prev_r || prev_m || scrolls_now != scrolls) {
                tell(&app, "pet-typing", types);
            }
            keys = keys_now;
            scrolls = scrolls_now;

            let in_use = last_activity.elapsed() < Duration::from_millis(120);
            std::thread::sleep(Duration::from_millis(if in_use { 7 } else { 20 }));
        }
    });
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn start_mouse_hook(_app: AppHandle) {}
