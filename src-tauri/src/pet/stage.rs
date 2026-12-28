//! Puts the pet and the laser on the screen: two small see-through windows that let every click through, and the loop that
//! keeps them moving. They are only as big as what they show, so there is little to draw and little for Windows to blend.

use super::brain::{Brain, Prefs, Sound};
use super::canvas::Canvas;
use super::clips::Clip;
use super::hand::Style;
use super::look::{outline, Look};
use super::math::smoothstep;
use super::skeleton;
use super::speaker::Speaker;
use crate::modes::save_prefs;
use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tiny_skia::{Color, PixmapMut};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmFlush, DwmGetCompositionTimingInfo, DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK, DWM_TIMING_INFO,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW, MonitorFromPoint, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateWaitableTimerExW, SetEvent, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
    TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, MsgWaitForMultipleObjectsEx, PeekMessageW,
    RegisterClassW, SetWindowDisplayAffinity, ShowWindow, UpdateLayeredWindow, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE,
    QS_ALLINPUT, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

static NEWS: Mutex<Vec<(String, Value)>> = Mutex::new(Vec::new());
static BELL: AtomicIsize = AtomicIsize::new(0); // rings when there is news. Made once and kept
static RESTING: AtomicBool = AtomicBool::new(false); // only then does the pointer have to ring. It is looked up for every frame
static PET_WINDOW: AtomicIsize = AtomicIsize::new(0);
static DOT_WINDOW: AtomicIsize = AtomicIsize::new(0);
static SCREEN_CHANGED: AtomicBool = AtomicBool::new(false);
/// Where the mouse was, at least 4 ms apart, and then where it last was, as Windows reported it. Some mice report 1000
/// times a second, too often to tell the speed from two in a row
static MOVES: Mutex<[Option<(i32, i32, Instant)>; 3]> = Mutex::new([None; 3]);
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Tells the pet what the mouse does, or what you chose in the menu.
pub fn tell<T: Serialize>(event: &str, payload: T) {
    if event == "pet-pointer" {
        if RESTING.swap(false, Ordering::SeqCst) {
            ring();
        }
        return;
    }
    if let (Ok(mut news), Ok(payload)) = (NEWS.lock(), serde_json::to_value(payload)) {
        news.push((event.to_string(), payload));
    }
    ring();
}

/// Remembers when the mouse got here.
pub fn moved(x: i32, y: i32) {
    if let Ok(mut moves) = MOVES.lock() {
        let to = Some((x, y, Instant::now()));
        if moves[1].is_none_or(|mark| mark.2.elapsed() >= Duration::from_millis(4)) {
            moves[0] = moves[1];
            moves[1] = to;
        }
        moves[2] = to;
    }
}

/// How far the pointer was from its last report at that moment. Every frame asks for the same moment after a refresh, and
/// that keeps its steps even. One that slows down or stops is drawn exactly where it is.
fn lead(cursor: POINT, zoom: f64, moment: Instant) -> (f64, f64) {
    let Some([Some(from), _, Some(to)]) = MOVES.lock().ok().map(|moves| *moves) else { return (0.0, 0.0) };
    if (to.0, to.1) != (cursor.x, cursor.y) {
        return (0.0, 0.0);
    }
    let ms = |later: Instant, sooner: Instant| later.saturating_duration_since(sooner).as_secs_f64() * 1000.0;
    let age = ms(moment, to.2) - ms(to.2, moment);
    let span = ms(to.2, from.2).clamp(4.0, 40.0) * zoom;
    let (vx, vy) = ((to.0 - from.0) as f64 / span, (to.1 - from.1) as f64 / span);
    let far = age.clamp(-4.0, 8.0) * smoothstep(0.15, 0.6, vx.hypot(vy)) * (1.0 - smoothstep(13.0, 24.0, age));
    (vx * far, vy * far)
}

fn ring() {
    let bell = BELL.load(Ordering::Acquire);
    if bell != 0 {
        unsafe { SetEvent(bell as HANDLE) };
    }
}

/// The windows of the pet and of the laser above it, once they are there.
pub fn windows() -> Option<(HWND, HWND)> {
    let (pet, dot) = (PET_WINDOW.load(Ordering::Acquire), DOT_WINDOW.load(Ordering::Acquire));
    (dot != 0).then_some((pet as HWND, dot as HWND))
}

/// `on` is false while everything is paused.
pub fn start(app: AppHandle, prefs: Prefs, on: bool) {
    stop();
    if let (Ok(mut thread), Ok(mut news)) = (THREAD.lock(), NEWS.lock()) {
        news.clear();
        *thread = Some(std::thread::spawn(move || unsafe { run(app, prefs, on) }));
    }
}

/// Ends it, and waits until its windows are gone.
pub fn stop() {
    let thread = THREAD.lock().ok().and_then(|mut thread| thread.take());
    if let Some(thread) = thread {
        tell("stop", true);
        let _ = thread.join();
    }
}

/// A screen: its corner and size in pixels, and how many of them one unit takes.
#[derive(Clone, Copy)]
struct Screen {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    zoom: f64,
}

impl Screen {
    unsafe fn under(p: POINT) -> Self {
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Self { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0, zoom: 1.0 };
        }
        let (mut dpi, mut dpi_y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let RECT { left, top, right, bottom } = info.rcMonitor;
        Self { x: left as f64, y: top as f64, w: (right - left) as f64, h: (bottom - top) as f64, zoom: dpi.max(48) as f64 / 96.0 }
    }
    /// Where a pixel is, in units from its corner.
    fn local(&self, p: POINT) -> (f64, f64) {
        ((p.x as f64 - self.x) / self.zoom, (p.y as f64 - self.y) / self.zoom)
    }
    fn size(&self) -> (f64, f64) {
        (self.w / self.zoom, self.h / self.zoom)
    }
}

/// One of the see-through windows, with the picture it shows.
struct Layer {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    w: i32,
    h: i32,
    room: i32, // pixels to spare on each side
    place: [i32; 4], // left, top, right and bottom on its screen
    shown: bool,
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_DISPLAYCHANGE || msg == WM_DPICHANGED {
        SCREEN_CHANGED.store(true, Ordering::Relaxed);
    }
    DefWindowProcW(hwnd, msg, w, l)
}

impl Layer {
    /// `below` is the window that always stays under this one. With some `room` it stays where it is while its picture
    /// changes a little: whenever a window moves or grows, Windows tells the app under the mouse that the mouse has
    /// moved, and apps that hide the pointer while you type show it again.
    unsafe fn new(below: HWND, room: i32) -> Self {
        let name: Vec<u16> = "CursorPawsLayer\0".encode_utf16().collect();
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(on_message);
        class.hInstance = GetModuleHandleW(std::ptr::null());
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class); // the second time it is there already
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let no = std::ptr::null_mut();
        let hwnd = CreateWindowExW(style, name.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 1, 1, below, no, class.hInstance, no);
        let yes = 1u32;
        DwmSetWindowAttribute(hwnd, DWMWA_EXCLUDED_FROM_PEEK as u32, &yes as *const u32 as _, 4);
        Self { hwnd, dc: CreateCompatibleDC(no), bitmap: no, bits: std::ptr::null_mut(), w: 0, h: 0, room, place: [0; 4], shown: false }
    }

    /// Makes room for a picture, with some to spare so this isn't needed for every frame.
    unsafe fn fit(&mut self, w: i32, h: i32) -> bool {
        if !self.bits.is_null() && w <= self.w && h <= self.h && w + 160 > self.w {
            return true;
        }
        let (w, h) = ((w + 63) & !31, (h + 63) & !31);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // from the top down
            biPlanes: 1,
            biBitCount: 32,
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            return false;
        }
        SelectObject(self.dc, bitmap);
        if !self.bitmap.is_null() {
            DeleteObject(self.bitmap);
        }
        (self.bitmap, self.bits, self.w, self.h) = (bitmap, bits as *mut u8, w, h);
        true
    }

    /// Shows what `draw` draws in this area of the screen, in units. Nothing of it gets onto the next screen.
    unsafe fn show(&mut self, screen: &Screen, area: [f64; 4], solid: f64, draw: impl FnOnce(&mut Canvas)) {
        let (right, bottom) = (screen.w as i32, screen.h as i32);
        let need = [
            ((area[0] * screen.zoom).floor() as i32 - 1).max(0),
            ((area[1] * screen.zoom).floor() as i32 - 1).max(0),
            ((area[2] * screen.zoom).ceil() as i32 + 1).min(right),
            ((area[3] * screen.zoom).ceil() as i32 + 1).min(bottom),
        ];
        if need[0] >= need[2] || need[1] >= need[3] {
            return self.hide();
        }
        let spare = [need[0] - self.place[0], need[1] - self.place[1], self.place[2] - need[2], self.place[3] - need[3]];
        let fits = spare.iter().all(|s| *s >= 0) && self.place[2] <= right && self.place[3] <= bottom;
        if !fits || spare[0] + spare[2] > self.room * 5 || spare[1] + spare[3] > self.room * 5 {
            let room = self.room;
            self.place = [(need[0] - room).max(0), (need[1] - room).max(0), (need[2] + room).min(right), (need[3] + room).min(bottom)];
        }
        let [left, top, right, bottom] = self.place;
        let (w, h) = (right - left, bottom - top);
        if !self.fit(w, h) {
            return self.hide();
        }
        let pixels = std::slice::from_raw_parts_mut(self.bits, (self.w * h * 4) as usize);
        let Some(mut picture) = PixmapMut::from_bytes(pixels, self.w as u32, h as u32) else { return };
        picture.fill(Color::TRANSPARENT);
        draw(&mut Canvas::new(picture, screen.zoom, -left as f64, -top as f64));

        let at = POINT { x: screen.x as i32 + left, y: screen.y as i32 + top };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (solid * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let from = POINT { x: 0, y: 0 };
        UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), &at, &SIZE { cx: w, cy: h }, self.dc, &from, 0, &blend, ULW_ALPHA);
        if !self.shown {
            self.shown = true;
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    unsafe fn hide(&mut self) {
        if std::mem::replace(&mut self.shown, false) {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteDC(self.dc);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

/// Leaves both windows out of screenshots, recordings and shared screens, unless asked to show them.
unsafe fn show_in_captures(layers: [&Layer; 2], show: bool) {
    let how = if show || !crate::can_leave_out_of_captures() { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE };
    layers.iter().for_each(|layer| {
        SetWindowDisplayAffinity(layer.hwnd, how);
    });
}

unsafe fn run(app: AppHandle, prefs: Prefs, mut on: bool) {
    let no = std::ptr::null_mut();
    if BELL.load(Ordering::Acquire) == 0 {
        BELL.store(CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) as isize, Ordering::Release);
    }
    let bell = BELL.load(Ordering::Acquire) as HANDLE;
    let timer = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
    let mut pet = Layer::new(no, 32);
    let mut dot = Layer::new(pet.hwnd, 0);
    assert!(!pet.hwnd.is_null() && !dot.hwnd.is_null(), "no windows for the pet"); // then the page has to show it
    show_in_captures([&pet, &dot], prefs.captures);
    PET_WINDOW.store(pet.hwnd as isize, Ordering::Release);
    DOT_WINDOW.store(dot.hwnd as isize, Ordering::Release);

    let start = Instant::now();
    let mut cursor = POINT { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    let mut screen = Screen::under(cursor);
    let mut speaker = Speaker::new(prefs.sound, prefs.volume);
    let mut brain = Brain::new(prefs, screen.local(cursor), screen.size());
    let mut was_hidden = false;
    let mut pet_at = 0.0; // when each was last drawn
    let mut dot_at = 0.0;
    let mut dot_power = 0.0;
    let mut msg: MSG = std::mem::zeroed();
    let mut follows_refresh = false;
    let mut last = 0.0;

    'life: loop {
        while PeekMessageW(&mut msg, no, 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
        // Frames count from the refresh they follow, since this gets its turn a little earlier or later each time
        let late = if follows_refresh { since_refresh() } else { 0.0 };
        let now = (start.elapsed().as_secs_f64() - late).max(last);
        last = now;
        let here = cursor;
        GetCursorPos(&mut cursor);

        // Something happened, so show it right away, however deep the rest
        let news = NEWS.lock().map(|mut news| std::mem::take(&mut *news)).unwrap_or_default();
        let mut redraw = !news.is_empty();
        if SCREEN_CHANGED.swap(false, Ordering::Relaxed) || news.iter().any(|(event, _)| event == "pet-monitor-changed") {
            screen = Screen::under(cursor);
            let (x, y) = screen.local(cursor);
            brain.change_screen(x, y, screen.size());
            redraw = true;
        }
        for (event, what) in news {
            match event.as_str() {
                "stop" => {
                    speaker.play(Sound::Hush, brain.skin);
                    break 'life;
                }
                "pet-toggle" => {
                    on = what == true;
                    pet_at = now;
                    if !on {
                        brain.pause();
                    }
                }
                "tray-toggle-sound" => {
                    brain.prefs.sound = what == true;
                    speaker.turn(brain.prefs.sound, brain.skin);
                    save_prefs(&app, &brain.prefs);
                }
                "tray-toggle-captures" => {
                    brain.prefs.captures = what == true;
                    show_in_captures([&pet, &dot], brain.prefs.captures);
                    save_prefs(&app, &brain.prefs);
                }
                _ => hear(&app, &mut brain, now, &event, &what),
            }
        }
        if !on {
            pet.hide();
            dot.hide();
            brain.sounds.drain(..).for_each(|sound| speaker.play(sound, brain.skin));
            MsgWaitForMultipleObjectsEx(1, &bell, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            continue;
        }
        if (here.x, here.y) != (cursor.x, cursor.y) {
            let (x, y) = screen.local(cursor);
            brain.point(x, y, now);
        }

        // On fast screens the pet keeps to about 60 to 80 frames a second, and only the pointer gets more
        if let Some(pace) = brain.pace(now) {
            if redraw || now - pet_at >= pace - 0.0045 {
                brain.step(now - pet_at, now);
                pet_at = now;
                if brain.solid > 0.0 && !brain.is_away() {
                    show_pet(&mut pet, &screen, &brain);
                } else {
                    pet.hide();
                }
            }
        } else {
            pet.hide();
        }
        brain.sounds.drain(..).for_each(|sound| speaker.play(sound, brain.skin));
        speaker.purr(brain.purr, brain.skin.species);
        if brain.is_hidden() != was_hidden {
            was_hidden = brain.is_hidden();
            let _ = app.emit("overlay-cat-hidden", was_hidden);
        }

        let pointed = brain.is_pointed(now);
        let lively = brain.has_pointer() && (pointed || brain.hand.is_busy());
        if brain.has_pointer() {
            let power = brain.laser_power(now);
            if redraw || lively && now - dot_at >= if pointed { 0.0055 } else { 0.0115 } || (power - dot_power).abs() > 0.004 {
                let ((x, y), (ahead_x, ahead_y)) = (screen.local(cursor), lead(cursor, screen.zoom, start + Duration::from_secs_f64(now + 0.002)));
                brain.hand.step(x + ahead_x, y + ahead_y, (now - dot_at).min(if lively { 0.08 } else { 0.016 }));
                (dot_at, dot_power) = (now, power);
                let style = Style {
                    paw: brain.prefs.cursor_toy == "paw",
                    skin: brain.skin,
                    outline: brain.prefs.outline,
                    plain: brain.plain(),
                    power,
                };
                dot.show(&screen, brain.hand.area(), 1.0, |canvas| brain.hand.draw(canvas, &style));
            }
        } else {
            dot.hide();
        }

        // Sleeps until something is due. While anything moves, new frames start right after each refresh of the screen
        let pace = brain.pace(now);
        let smooth = lively || pace.is_some_and(|p| p < 0.02);
        let spare = pace.map(|p| pet_at + p - now);
        follows_refresh = lively || smooth;
        if pointed && lively {
            wait_for_screen(timer);
        } else if smooth {
            let spare = spare.filter(|_| pace.is_some_and(|p| p < 0.02)).unwrap_or(0.016);
            if spare > 0.009 {
                rest(bell, timer, Some(spare - 0.0045));
            }
            wait_for_screen(timer);
        } else {
            RESTING.store(true, Ordering::SeqCst);
            let mut now_at = cursor;
            GetCursorPos(&mut now_at);
            if (now_at.x, now_at.y) == (cursor.x, cursor.y) {
                rest(bell, timer, spare.map(|s| s.max(0.001)));
            } // or else it moved just before it had to ring
            RESTING.store(false, Ordering::SeqCst);
        }
    }
    DOT_WINDOW.store(0, Ordering::Release);
    PET_WINDOW.store(0, Ordering::Release);
    drop(dot);
    drop(pet);
    CloseHandle(timer);
}

unsafe fn show_pet(layer: &mut Layer, screen: &Screen, brain: &Brain) {
    // Hanging down from the top edge it is drawn round its feet and then turned over
    let (x, y) = if brain.flip { (0.0, 0.0) } else { (brain.x, brain.y) };
    let shadow = brain.prefs.shadow && !brain.flip;
    let skel = skeleton::build(&brain.pose, brain.yaw, x, y, brain.size(), brain.skin);
    let outline = outline(brain.prefs.outline, brain.size());
    let look = Look { skin: brain.skin, skel: &skel, pose: &brain.pose, s: brain.size(), outline };
    let [l, t, r, b] = look.area(shadow);
    let area = if brain.flip { [brain.x - r, brain.y - b, brain.x - l, brain.y - t] } else { [l, t, r, b] };
    layer.show(screen, area, brain.solid, |canvas| {
        if brain.flip {
            canvas.translate(brain.x, brain.y);
            canvas.rotate(std::f64::consts::PI);
        }
        look.draw(canvas, shadow);
    });
}

/// Waits until there is news, or for some seconds.
unsafe fn rest(bell: HANDLE, timer: HANDLE, seconds: Option<f64>) {
    let handles = [bell, timer];
    let mut count = 1;
    if let Some(seconds) = seconds {
        let due = -(seconds * 1e7) as i64;
        SetWaitableTimer(timer, &due, 0, None, std::ptr::null(), 0);
        count = 2;
    }
    MsgWaitForMultipleObjectsEx(count, handles.as_ptr(), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
}

/// Seconds since the screen last refreshed.
unsafe fn since_refresh() -> f64 {
    let mut info: DWM_TIMING_INFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<DWM_TIMING_INFO>() as u32;
    let (mut ticks, mut a_second) = (0, 0);
    QueryPerformanceCounter(&mut ticks);
    QueryPerformanceFrequency(&mut a_second);
    if DwmGetCompositionTimingInfo(std::ptr::null_mut(), &mut info) != 0 || info.qpcRefreshPeriod == 0 {
        return 0.0;
    }
    (ticks - info.qpcVBlank as i64).rem_euclid(info.qpcRefreshPeriod as i64) as f64 / a_second as f64
}

/// Waits until Windows has put the last frame on the screen.
unsafe fn wait_for_screen(timer: HANDLE) {
    let before = Instant::now();
    if DwmFlush() != 0 || before.elapsed().as_micros() < 300 {
        // It doesn't wait while the screen is off
        rest(timer, timer, Some(0.004));
    }
}

/// What the mouse did, or what you chose in the menu.
fn hear(app: &AppHandle, brain: &mut Brain, now: f64, event: &str, what: &Value) {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let prefs = &mut brain.prefs;
    match event {
        "pet-click" => brain.click(match what["button"].as_str() {
            Some("left") => Clip::LeftPaw,
            Some("right") => Clip::RightPaw,
            _ => Clip::BothPaws,
        }),
        "pet-drag" => brain.drag(what == true),
        "pet-held" => brain.hand.held = what == true,
        "pet-shape" => brain.hand.shape = text(what),
        "pet-typing" => brain.typing = what == true,
        "pet-scroll" => brain.scroll(-what["delta"].as_f64().unwrap_or(0.0) / 120.0, now),
        // A full-screen video or game hid the pointer, or shows it again. If you hid the pet yourself it stays hidden
        "pet-away" => {
            if (what == true) != brain.is_hidden() && (!brain.is_hidden() || brain.by_itself) {
                brain.toggle(true);
            }
        }
        "tray-toggle-hide-cat" => brain.toggle(false),
        _ => {
            match event {
                "tray-select-skin" => brain.change_skin(&text(what)),
                "tray-set-scale" => prefs.scale = what.as_f64().unwrap_or(1.45).clamp(0.4, 2.5),
                "tray-set-speed" => prefs.follow_speed = what.as_f64().unwrap_or(1.0).clamp(0.5, 2.5),
                "tray-set-cursor-toy" => prefs.cursor_toy = text(what),
                "tray-set-hide-edge" => prefs.hide_edge = text(what),
                "tray-set-fade" if what[0] == "typing" => prefs.fades.typing = text(&what[1]),
                "tray-set-fade" => prefs.fades.asleep = text(&what[1]),
                "tray-toggle-outline" => prefs.outline = what == true,
                "tray-toggle-shadow" => prefs.shadow = what == true,
                _ => return,
            }
            save_prefs(app, &brain.prefs);
        }
    }
}
