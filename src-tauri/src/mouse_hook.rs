// Zero-lag cross-platform global OS monitor:
// - Windows: adaptive 50Hz->25Hz GetCursorPos + GetAsyncKeyState (clicks, hold-and-drag),
//   Snipping Tool cursor safety, HWND_TOPMOST re-assertion, and a lock-free AtomicI32 WH_MOUSE_LL wheel counter (<5ns).
// - macOS: 50Hz CoreGraphics CGEventGetLocation + CGEventSourceButtonState (zero Accessibility prompts!).

use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize)]
pub struct PointerPayload {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Serialize)]
pub struct ClickPayload {
    pub button: &'static str,
}

#[derive(Clone, Serialize)]
pub struct ScrollPayload {
    pub delta: i32,
}

#[cfg(windows)]
pub fn start_mouse_hook(app: AppHandle) {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::Duration;
    use tauri::{Manager, PhysicalPosition, PhysicalSize};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetMessageW, GetWindowTextW, SetWindowPos, SetWindowsHookExW, TranslateMessage, HHOOK,
        HWND_TOPMOST, MSG, MSLLHOOKSTRUCT, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
        SWP_NOSIZE, WH_MOUSE_LL, WM_MOUSEWHEEL,
    };

    static SCROLL_ACCUM: AtomicI32 = AtomicI32::new(0);

    // Ultra-tiny lock-free hook ONLY for scroll wheel: zero IPC, zero allocations, <5ns execution.
    unsafe extern "system" fn wheel_hook_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 && wparam as u32 == WM_MOUSEWHEEL {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            let delta = ((info.mouseData >> 16) as i16) as i32;
            SCROLL_ACCUM.fetch_add(delta, Ordering::Relaxed);
        }
        CallNextHookEx(std::ptr::null_mut() as HHOOK, code, wparam, lparam)
    }

    std::thread::spawn(move || unsafe {
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(wheel_hook_proc), std::ptr::null_mut(), 0);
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

        let mut idle_ticks: u32 = 0;
        let mut sys_check_tick: u32 = 0;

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
                if GetCursorPos(&mut pt) != 0 && (pt.x != prev_x || pt.y != prev_y) {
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
                                    let _ = app.emit_to(
                                        "overlay",
                                        "pet-monitor-changed",
                                        PointerPayload {
                                            x: (pt.x - cur_mon.0) as f64,
                                            y: (pt.y - cur_mon.1) as f64,
                                        },
                                    );
                                }
                            }
                        }
                    }

                    let _ = app.emit_to(
                        "overlay",
                        "pet-pointer",
                        PointerPayload {
                            x: (pt.x - cur_mon.0) as f64,
                            y: (pt.y - cur_mon.1) as f64,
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
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "left" });
                }
                if l && !is_dragging && ((prev_x - down_x).abs() > 10 || (prev_y - down_y).abs() > 10) {
                    is_dragging = true;
                    let _ = app.emit_to("overlay", "pet-drag", true);
                }
                if !l && is_dragging {
                    is_dragging = false;
                    let _ = app.emit_to("overlay", "pet-drag", false);
                }

                if r && !prev_r {
                    had_activity = true;
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "right" });
                }
                if m && !prev_m {
                    had_activity = true;
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "middle" });
                }
                prev_l = l;
                prev_r = r;
                prev_m = m;

                // Every ~120ms: check Snipping Tool cursor safety and keep the overlay HWND cleanly
                // at the top of HWND_TOPMOST above newly opened topmost apps!
                sys_check_tick = sys_check_tick.wrapping_add(1);
                if sys_check_tick % 6 == 0 {
                    // Re-assert overlay at top of HWND_TOPMOST band (never activates or steals focus!)
                    if let Some(overlay) = app.get_webview_window("overlay") {
                        if let Ok(raw_hwnd) = overlay.hwnd() {
                            SetWindowPos(
                                raw_hwnd.0 as HWND,
                                HWND_TOPMOST,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                            );
                        }
                    }

                    let hwnd = GetForegroundWindow();
                    if !hwnd.is_null() {
                        // Detect Windows Snipping Tool / Screen Snipping overlay -> temporarily restore real OS cursor!
                        let mut title_buf = [0u16; 128];
                        let tlen = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                        let title = if tlen > 0 {
                            String::from_utf16_lossy(&title_buf[..tlen as usize]).to_lowercase()
                        } else {
                            String::new()
                        };
                        let mut cls_buf = [0u16; 128];
                        let clen = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
                        let cls = if clen > 0 {
                            String::from_utf16_lossy(&cls_buf[..clen as usize]).to_lowercase()
                        } else {
                            String::new()
                        };
                        let is_screenshot_overlay = title.contains("snipping")
                            || title.contains("screen clipping")
                            || cls.contains("snipping")
                            || cls.contains("xaml") && title.contains("capture");
                        crate::os_cursor::set_temp_suspended(is_screenshot_overlay);
                    }
                }
            }

            let scroll = SCROLL_ACCUM.swap(0, Ordering::Relaxed);
            if scroll != 0 {
                had_activity = true;
                let _ = app.emit_to("overlay", "pet-scroll", ScrollPayload { delta: scroll });
            }

            if had_activity {
                idle_ticks = 0;
            } else {
                idle_ticks = idle_ticks.saturating_add(1);
            }

            let sleep_ms = if idle_ticks > 75 { 40 } else { 20 };
            std::thread::sleep(Duration::from_millis(sleep_ms));
        }
    });
}

#[cfg(target_os = "macos")]
pub fn start_mouse_hook(app: AppHandle) {
    use std::ffi::c_void;
    use std::time::Duration;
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
    }

    const COMBINED_SESSION: i32 = 0;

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
                let ev = CGEventCreate(std::ptr::null());
                if !ev.is_null() {
                    let pt = CGEventGetLocation(ev);
                    CFRelease(ev);
                    if (pt.x - prev_x).abs() > 0.5 || (pt.y - prev_y).abs() > 0.5 {
                        prev_x = pt.x;
                        prev_y = pt.y;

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
                                            let _ = app.emit_to(
                                                "overlay",
                                                "pet-monitor-changed",
                                                PointerPayload { x: pt.x - cur_mon.0, y: pt.y - cur_mon.1 },
                                            );
                                            break;
                                        }
                                    }
                                }
                            }
                        }

                        let _ = app.emit_to(
                            "overlay",
                            "pet-pointer",
                            PointerPayload { x: pt.x - cur_mon.0, y: pt.y - cur_mon.1 },
                        );
                    }
                }

                let l = CGEventSourceButtonState(COMBINED_SESSION, 0);
                let r = CGEventSourceButtonState(COMBINED_SESSION, 1);
                let m = CGEventSourceButtonState(COMBINED_SESSION, 2);

                if l && !prev_l {
                    down_x = prev_x;
                    down_y = prev_y;
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "left" });
                }
                if l && !is_dragging && ((prev_x - down_x).abs() > 10.0 || (prev_y - down_y).abs() > 10.0) {
                    is_dragging = true;
                    let _ = app.emit_to("overlay", "pet-drag", true);
                }
                if !l && is_dragging {
                    is_dragging = false;
                    let _ = app.emit_to("overlay", "pet-drag", false);
                }

                if r && !prev_r {
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "right" });
                }
                if m && !prev_m {
                    let _ = app.emit_to("overlay", "pet-click", ClickPayload { button: "middle" });
                }
                prev_l = l;
                prev_r = r;
                prev_m = m;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn start_mouse_hook(_app: AppHandle) {}
