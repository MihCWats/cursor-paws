#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
#[cfg(windows)]
mod cursor_guard;
#[cfg(windows)]
mod modes;
mod mouse_hook;
mod os_cursor;
#[cfg(windows)]
mod pet;

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    webview::WebviewWindowBuilder,
    AppHandle, Emitter, Listener, Manager, PhysicalPosition, PhysicalSize, RunEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

static PET_VISIBLE: AtomicBool = AtomicBool::new(true);
static CAT_HIDDEN: AtomicBool = AtomicBool::new(false);
static HIDE_EDGE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static SOUND_ENABLED: AtomicBool = AtomicBool::new(true);
static STICKER_OUTLINE: AtomicBool = AtomicBool::new(false);
static PET_SHADOW: AtomicBool = AtomicBool::new(false);
static SHOW_IN_CAPTURES: AtomicBool = AtomicBool::new(false);
static HIDE_OS_CURSOR_WANTED: AtomicBool = AtomicBool::new(false);

const HIDE_EDGES: &[(&str, &str)] = &[
    ("top", "Top Edge (Default)"),
    ("left", "Left Edge"),
    ("right", "Right Edge"),
    ("off", "Off"),
];

/// When the pet can fade. Both choose from `FADES`, and are off at first.
const FADE_TIMES: &[(&str, &str)] = &[("typing", "While Typing"), ("asleep", "While Asleep")];
const FADES: &[(&str, &str)] = &[("off", "Off"), ("see", "See-Through"), ("hidden", "Hidden")];

/// Tells the pet what you chose in the menu.
fn tell_pet<T: serde::Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    #[cfg(windows)]
    if !modes::is_compatible() {
        return pet::stage::tell(event, payload);
    }
    let _ = app.emit_to("overlay", event, payload);
}

fn sync_os_cursor_visibility() {
    let should_hide = PET_VISIBLE.load(Ordering::Relaxed) && HIDE_OS_CURSOR_WANTED.load(Ordering::Relaxed);
    os_cursor::set_os_cursor_hidden(should_hide);
}

const CHARACTERS: &[(&str, &str)] = &[
    ("marmalade", "Orange Tabby"),
    ("midnight", "Black Cat"),
    ("tuxedo", "Tuxedo Cat"),
    ("calico", "Calico Cat"),
    ("siamese", "Siamese Cat"),
    ("smoke", "Grey Tabby"),
    ("fox", "Fox"),
    ("bunny", "Bunny"),
    ("bear", "Bear"),
    ("puppy", "Puppy"),
    ("santa", "Santa Paws"),
];

const SIZES: &[(&str, &str)] = &[
    ("0.5", "Tiny (50%)"),
    ("0.75", "Small (75%)"),
    ("1.0", "Medium (100%)"),
    ("1.45", "Big (145%)"),
    ("1.7", "Huge (170%)"),
    ("2.1", "Giant (210%)"),
];

const SPEEDS: &[(&str, &str)] = &[
    ("0.7", "Chill (0.7x)"),
    ("1.0", "Normal (1.0x)"),
    ("1.45", "Fast (1.45x)"),
    ("2.0", "Turbo (2.0x)"),
];

const CURSOR_TOYS: &[(&str, &str)] = &[
    ("laser", "Red Laser Dot"),
    ("paw", "Cat Paw"),
    ("none", "Normal Pointer"),
];

#[derive(Clone)]
struct TrayChecks {
    hide_cat: CheckMenuItem<tauri::Wry>,
    pause_all: CheckMenuItem<tauri::Wry>,
    sound: CheckMenuItem<tauri::Wry>,
    outline: CheckMenuItem<tauri::Wry>,
    shadow: CheckMenuItem<tauri::Wry>,
    captures: CheckMenuItem<tauri::Wry>,
    #[cfg(windows)]
    compatible: CheckMenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
    edges: Vec<(String, CheckMenuItem<tauri::Wry>)>,
    fades: Vec<(&'static str, &'static str, CheckMenuItem<tauri::Wry>)>,
    toys: Vec<(String, CheckMenuItem<tauri::Wry>)>,
    skins: Vec<(String, CheckMenuItem<tauri::Wry>)>,
    sizes: Vec<(f64, CheckMenuItem<tauri::Wry>)>,
    speeds: Vec<(f64, CheckMenuItem<tauri::Wry>)>,
}

impl TrayChecks {
    fn set_hidden(&self, hidden: bool) {
        let _ = self.hide_cat.set_checked(hidden);
    }
    fn set_paused(&self, paused: bool) {
        let _ = self.pause_all.set_checked(paused);
    }
    fn set_sound(&self, enabled: bool) {
        let _ = self.sound.set_checked(enabled);
    }
    fn set_shadow(&self, enabled: bool) {
        let _ = self.shadow.set_checked(enabled);
    }
    fn set_captures(&self, enabled: bool) {
        let _ = self.captures.set_checked(enabled);
    }
    #[cfg(windows)]
    fn set_compatible(&self, enabled: bool) {
        let _ = self.compatible.set_checked(enabled);
    }
    fn set_outline(&self, enabled: bool) {
        let _ = self.outline.set_checked(enabled);
    }
    fn set_autostart(&self, enabled: bool) {
        let _ = self.autostart.set_checked(enabled);
    }
    fn set_edge(&self, active: &str) {
        for (k, item) in &self.edges {
            let _ = item.set_checked(k == active);
        }
    }
    fn set_fade(&self, time: &str, active: &str) {
        for (_, how, item) in self.fades.iter().filter(|(when, _, _)| *when == time) {
            let _ = item.set_checked(*how == active);
        }
    }
    fn set_toy(&self, active: &str) {
        for (k, item) in &self.toys {
            let _ = item.set_checked(k == active);
        }
    }
    fn set_skin(&self, active: &str) {
        for (k, item) in &self.skins {
            let _ = item.set_checked(k == active);
        }
    }
    fn set_scale(&self, val: f64) {
        for (v, item) in &self.sizes {
            let _ = item.set_checked((*v - val).abs() <= 0.06);
        }
    }
    fn set_speed(&self, val: f64) {
        for (v, item) in &self.speeds {
            let _ = item.set_checked((*v - val).abs() <= 0.06);
        }
    }
}

/// Leaves the pet and its pointer out of screenshots, recordings and shared screens, unless asked to show them.
fn show_in_captures(app: &AppHandle, show: bool) {
    SHOW_IN_CAPTURES.store(show, Ordering::Relaxed);
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.set_content_protected(!show && can_leave_out_of_captures());
    }
}

/// Before Windows 10 2004 (build 19041) a window that is left out turns black instead, and ours covers the whole screen.
#[cfg(windows)]
fn can_leave_out_of_captures() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name) = (wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), wide("CurrentBuildNumber"));
    let mut build = [0u16; 16];
    let mut size = std::mem::size_of_val(&build) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            build.as_mut_ptr() as _,
            &mut size,
        )
    };
    let text = String::from_utf16_lossy(&build);
    found == 0 && text.trim_end_matches('\0').parse::<u32>().is_ok_and(|build| build >= 19041)
}

#[cfg(not(windows))]
fn can_leave_out_of_captures() -> bool {
    true
}

fn toggle_pet(app: &AppHandle, checks: &TrayChecks) {
    let next = !PET_VISIBLE.load(Ordering::Relaxed);
    PET_VISIBLE.store(next, Ordering::Relaxed);
    checks.set_paused(!next);
    sync_os_cursor_visibility();
    tell_pet(app, "pet-toggle", next);
}

/// Opens the see-through window with the page that shows the pet. `prefs` replaces the settings the page has saved.
fn open_page(app: &AppHandle, prefs: Option<String>, show: bool) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.first() else { return Ok(()) };
    let mut page = WebviewWindowBuilder::from_config(app, config)?.visible(show);
    if let Some(prefs) = prefs.and_then(|text| serde_json::to_string(&text).ok()) {
        // Only for the first load, or it would forget what you changed since
        page = page.initialization_script(format!(
            "if (!sessionStorage.getItem('opened')) {{ sessionStorage.setItem('opened', '1'); localStorage.setItem('cursor-paws-prefs-v1', {prefs}); }}"
        ));
    }
    page.build()?;
    configure_overlay_window(app);
    show_in_captures(app, SHOW_IN_CAPTURES.load(Ordering::Relaxed));
    Ok(())
}

fn configure_overlay_window(app: &AppHandle) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        // Fit full primary monitor & make completely click-through
        if let Ok(Some(monitor)) = overlay.primary_monitor() {
            let pos = monitor.position();
            let size = monitor.size();
            let _ = overlay.set_position(PhysicalPosition::new(pos.x, pos.y));
            let _ = overlay.set_size(PhysicalSize::new(size.width, size.height));
        }
        let _ = overlay.set_ignore_cursor_events(true);
        let _ = overlay.set_always_on_top(true);

        // On Windows, explicitly mark the overlay HWND as a non-activating tool window
        // (remove WS_EX_APPWINDOW) and exclude from Aero Peek so shells & fullscreen
        // detectors never mistake it for a normal fullscreen app window.
        #[cfg(target_os = "windows")]
        if let Ok(raw_hwnd) = overlay.hwnd() {
            use windows_sys::Win32::Foundation::HWND;
            use windows_sys::Win32::Graphics::Dwm::{
                DwmSetWindowAttribute, DWMWA_EXCLUDED_FROM_PEEK,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_APPWINDOW,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            };

            let hwnd = raw_hwnd.0 as HWND;
            modes::set_page_window(hwnd);
            unsafe {
                let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let new_style = (ex_style & !(WS_EX_APPWINDOW as isize))
                    | (WS_EX_TOOLWINDOW as isize)
                    | (WS_EX_NOACTIVATE as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );

                let exclude_peek: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_EXCLUDED_FROM_PEEK as u32,
                    &exclude_peek as *const u32 as *const std::ffi::c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

fn sd_segment_f32(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (pax, pay) = (px - ax, py - ay);
    let (bax, bay) = (bx - ax, by - ay);
    let denom = bax * bax + bay * bay;
    let h = if denom == 0.0 {
        0.0
    } else {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    };
    (pax - bax * h).hypot(pay - bay * h)
}

fn sd_triangle_f32(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    let d1 = sd_segment_f32(px, py, ax, ay, bx, by);
    let d2 = sd_segment_f32(px, py, bx, by, cx, cy);
    let d3 = sd_segment_f32(px, py, cx, cy, ax, ay);
    let d = d1.min(d2).min(d3);

    let e1 = (px - bx) * (ay - by) - (ax - bx) * (py - by);
    let e2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy);
    let e3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay);
    let has_neg = e1 < 0.0 || e2 < 0.0 || e3 < 0.0;
    let has_pos = e1 > 0.0 || e2 > 0.0 || e3 > 0.0;
    if !(has_neg && has_pos) { -d } else { d }
}

fn build_tray_icon_image(hidden: bool) -> Image<'static> {
    // Crisp 4x4 supersampled 32x32 Orange Tabby silhouette icon (no white border)
    // When cat is hidden off-screen, coat dims slightly and eyes close into sleepy dashes
    const SIZE: u32 = 32;
    const SS: u32 = 4;
    let inv_ss = 1.0 / (SS * SS) as f32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    for py in 0..SIZE {
        for px in 0..SIZE {
            let (mut ar, mut ag, mut ab, mut aa) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for sy in 0..SS {
                let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / SIZE as f32 * 2.0 - 1.0;
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / SIZE as f32 * 2.0 - 1.0;

                    let hx = x / 0.78;
                    let hy = (y - 0.16) / 0.65;
                    let k0 = hx.hypot(hy);
                    let d_head = if k0 == 0.0 {
                        -0.65
                    } else {
                        let k1 = (hx / 0.78).hypot(hy / 0.65);
                        k0 * (k0 - 1.0) / k1
                    };

                    let ax = x.abs();
                    let d_ear = sd_triangle_f32(ax, y, 0.67, 0.02, 0.61, -0.82, 0.11, -0.34) - 0.055;
                    let k = 0.09_f32;
                    let h = (k - (d_head - d_ear).abs()).max(0.0) / k;
                    let d_cat = d_head.min(d_ear) - h * h * k * 0.25;
                    if d_cat > 0.0 {
                        continue;
                    }

                    let t_grad = ((y + 0.75) / 1.55).clamp(0.0, 1.0);
                    let mut r = 247.0 * (1.0 - t_grad) + 218.0 * t_grad;
                    let mut g = 158.0 * (1.0 - t_grad) + 109.0 * t_grad;
                    let mut b = 72.0 * (1.0 - t_grad) + 22.0 * t_grad;

                    if d_cat > -0.05 {
                        let edge_t = (d_cat + 0.05) / 0.05;
                        r *= 1.0 - 0.13 * edge_t;
                        g *= 1.0 - 0.15 * edge_t;
                        b *= 1.0 - 0.17 * edge_t;
                    }

                    // Peachy-pink inner ears
                    if sd_triangle_f32(ax, y, 0.53, -0.12, 0.54, -0.66, 0.24, -0.36) - 0.028 <= 0.0 {
                        r = 244.0;
                        g = 169.0;
                        b = 153.0;
                    }

                    // Classic Orange Tabby forehead & cheek stripes
                    if sd_segment_f32(x, y, 0.0, -0.50, 0.0, -0.21) < 0.052
                        || sd_segment_f32(ax, y, 0.18, -0.47, 0.15, -0.23) < 0.044
                        || sd_segment_f32(ax, y, 0.55, 0.21, 0.76, 0.16) < 0.038
                        || sd_segment_f32(ax, y, 0.53, 0.35, 0.73, 0.34) < 0.036
                    {
                        r = 184.0;
                        g = 78.0;
                        b = 16.0;
                    }

                    // Cute rosy-pink button nose
                    let nx = x / 0.10;
                    let ny = (y - 0.31) / 0.072;
                    if nx * nx + ny * ny <= 1.0 {
                        r = 224.0;
                        g = 123.0;
                        b = 114.0;
                    }

                    // Eyes (glossy espresso with white shine when active; sleepy closed dashes when hidden)
                    for ex in [-0.30_f32, 0.30_f32] {
                        let ey = 0.15_f32;
                        if hidden {
                            if (x - ex).abs() < 0.15 && (y - (ey + 0.02)).abs() < 0.045 {
                                r = 42.0;
                                g = 22.0;
                                b = 10.0;
                            }
                        } else if ((x - ex) / 0.16).hypot((y - ey) / 0.18) < 1.0 {
                            r = 30.0;
                            g = 17.0;
                            b = 8.0;
                            if (x - (ex - 0.05)).hypot(y - (ey - 0.055)) < 0.056 {
                                r = 255.0;
                                g = 255.0;
                                b = 255.0;
                            }
                        }
                    }

                    let a = if hidden {
                        // Slightly muted warm orange when napping off-screen
                        r = r * 0.78 + 38.0;
                        g = g * 0.78 + 26.0;
                        b = b * 0.78 + 18.0;
                        205.0
                    } else {
                        255.0
                    };

                    ar += r * a;
                    ag += g * a;
                    ab += b * a;
                    aa += a;
                }
            }

            if aa > 0.0 {
                let idx = ((py * SIZE + px) * 4) as usize;
                rgba[idx] = (ar / aa).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (ag / aa).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (ab / aa).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = (aa * inv_ss).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

/// What the tray icon says when the mouse rests on it.
fn tray_tip() -> String {
    let hidden = CAT_HIDDEN.load(Ordering::Relaxed);
    let edge = HIDE_EDGE.lock().map(|e| e.clone()).unwrap_or_default();
    match (hidden, edge.as_str()) {
        (true, "off") => "Cursor Paws (Hidden — call it back from the menu)".into(),
        (true, _) => "Cursor Paws (Hidden — double-bump edge or use the menu to summon)".into(),
        (false, "off") => "Cursor Paws".into(),
        (false, edge) => format!("Cursor Paws (Double-bump {} edge to hide)", if edge.is_empty() { "top" } else { edge }),
    }
}

fn set_hide_edge(app: &AppHandle, checks: &TrayChecks, edge: &str) {
    checks.set_edge(edge);
    if let Ok(mut current) = HIDE_EDGE.lock() {
        *current = edge.to_string();
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(tray_tip()));
    }
}

fn update_tray_hidden_visual(app: &AppHandle, hidden: bool) {
    CAT_HIDDEN.store(hidden, Ordering::Relaxed);
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_icon(Some(build_tray_icon_image(hidden)));
        let _ = tray.set_tooltip(Some(tray_tip()));
    }
}

/// Shows your saved choices in the menu.
fn apply_prefs(app: &AppHandle, checks: &TrayChecks, val: &serde_json::Value) {
    if let Some(toy) = val.get("cursorToy").and_then(|v| v.as_str()) {
        HIDE_OS_CURSOR_WANTED.store(toy != "none", Ordering::Relaxed);
        sync_os_cursor_visibility();
        checks.set_toy(toy);
    }
    if let Some(snd) = val.get("sound").and_then(|v| v.as_bool()) {
        SOUND_ENABLED.store(snd, Ordering::Relaxed);
        checks.set_sound(snd);
    }
    if let Some(sh) = val.get("shadow").and_then(|v| v.as_bool()) {
        PET_SHADOW.store(sh, Ordering::Relaxed);
        checks.set_shadow(sh);
    }
    if let Some(show) = val.get("captures").and_then(|v| v.as_bool()) {
        show_in_captures(app, show);
        checks.set_captures(show);
    }
    if let Some(out) = val.get("outline").and_then(|v| v.as_bool()) {
        STICKER_OUTLINE.store(out, Ordering::Relaxed);
        checks.set_outline(out);
    }
    if let Some(edge) = val.get("hideEdge").and_then(|v| v.as_str()) {
        set_hide_edge(app, checks, edge);
    }
    for (time, _) in FADE_TIMES {
        if let Some(how) = val.get("fades").and_then(|v| v.get(time)).and_then(|v| v.as_str()) {
            checks.set_fade(time, how);
        }
    }
    if let Some(skin_id) = val.get("skinId").and_then(|v| v.as_str()) {
        checks.set_skin(skin_id);
    }
    if let Some(sc) = val.get("scale").and_then(|v| v.as_f64()) {
        checks.set_scale(sc);
    }
    if let Some(sp) = val.get("followSpeed").and_then(|v| v.as_f64()) {
        checks.set_speed(sp);
    }
}

fn main() {
    #[cfg(windows)]
    if cursor_guard::run_if_requested() {
        return;
    }

    // Always restore the real OS cursor if anything ever panics!
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        os_cursor::restore_os_cursor();
        default_hook(info);
    }));

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            #[cfg(windows)]
            let prefs = modes::start(&handle)?;
            #[cfg(not(windows))]
            open_page(&handle, None, true)?;
            mouse_hook::start_mouse_hook(handle.clone());

            // Build System Tray / macOS Menu Bar menu with standardized native checkmarks for all active options!
            let item_hide = CheckMenuItem::with_id(app, "hide_cat", "Hide Pet", true, false, None::<&str>)?;
            let pause_label = if cfg!(target_os = "macos") { "Pause All  (Ctrl+Option+Cmd+C)" } else { "Pause All  (Ctrl+Alt+C)" };
            let item_toggle = CheckMenuItem::with_id(app, "toggle", pause_label, true, false, None::<&str>)?;
            let item_sound = CheckMenuItem::with_id(app, "sound", "Sound Effects", true, true, None::<&str>)?;
            let item_outline = CheckMenuItem::with_id(app, "outline", "White Outline", true, false, None::<&str>)?;
            let item_shadow = CheckMenuItem::with_id(app, "shadow", "Pet Shadow", true, false, None::<&str>)?;
            let item_captures = CheckMenuItem::with_id(
                app,
                "captures",
                "Show in Screenshots and Screen Sharing",
                true,
                false,
                None::<&str>,
            )?;
            #[cfg(windows)]
            let item_compatible =
                CheckMenuItem::with_id(app, "compatible", "Compatibility Mode", true, modes::is_compatible(), None::<&str>)?;
            let item_autostart = CheckMenuItem::with_id(
                app,
                "autostart",
                "Launch at Startup",
                true,
                autostart::is_enabled(),
                None::<&str>,
            )?;
            let item_quit = MenuItem::with_id(app, "quit", "Quit Cursor Paws", true, None::<&str>)?;

            let edge_submenu = Submenu::new(app, "Double-Bump to Hide", true)?;
            let mut edge_items = Vec::new();
            for (id, label) in HIDE_EDGES {
                let mi = CheckMenuItem::with_id(app, format!("edge:{}", id), *label, true, *id == "top", None::<&str>)?;
                edge_submenu.append(&mi)?;
                edge_items.push(((*id).to_string(), mi));
            }

            // The menu closes after every click, so both lists are in the open and each choice takes only one
            let fade_submenu = Submenu::new(app, "Fade Pet", true)?;
            let mut fade_items = Vec::new();
            for (time, heading) in FADE_TIMES.iter().copied() {
                if !fade_items.is_empty() {
                    fade_submenu.append(&PredefinedMenuItem::separator(app)?)?;
                }
                fade_submenu.append(&MenuItem::new(app, heading, false, None::<&str>)?)?;
                for (how, label) in FADES.iter().copied() {
                    let mi = CheckMenuItem::with_id(app, format!("fade:{time}:{how}"), label, true, how == "off", None::<&str>)?;
                    fade_submenu.append(&mi)?;
                    fade_items.push((time, how, mi));
                }
            }

            let toy_submenu = Submenu::new(app, "Cursor", true)?;
            let mut toy_items = Vec::new();
            for (id, label) in CURSOR_TOYS {
                let mi = CheckMenuItem::with_id(app, format!("toy:{}", id), *label, true, *id == "laser", None::<&str>)?;
                toy_submenu.append(&mi)?;
                toy_items.push(((*id).to_string(), mi));
            }

            let mut skin_items = Vec::new();
            let char_submenu = Submenu::new(app, "Choose Character", true)?;
            for (id, label) in CHARACTERS {
                let mi = CheckMenuItem::with_id(app, format!("skin:{}", id), *label, true, *id == "marmalade", None::<&str>)?;
                char_submenu.append(&mi)?;
                skin_items.push(((*id).to_string(), mi));
            }

            let size_submenu = Submenu::new(app, "Pet Size", true)?;
            let mut size_items = Vec::new();
            for (val, label) in SIZES {
                let parsed = val.parse::<f64>().unwrap_or(1.45);
                let mi = CheckMenuItem::with_id(app, format!("size:{}", val), *label, true, (parsed - 1.45).abs() < 0.01, None::<&str>)?;
                size_submenu.append(&mi)?;
                size_items.push((parsed, mi));
            }

            let speed_submenu = Submenu::new(app, "Follow Speed", true)?;
            let mut speed_items = Vec::new();
            for (val, label) in SPEEDS {
                let parsed = val.parse::<f64>().unwrap_or(1.0);
                let mi = CheckMenuItem::with_id(app, format!("speed:{}", val), *label, true, (parsed - 1.0).abs() < 0.01, None::<&str>)?;
                speed_submenu.append(&mi)?;
                speed_items.push((parsed, mi));
            }

            let checks = TrayChecks {
                hide_cat: item_hide.clone(),
                pause_all: item_toggle.clone(),
                sound: item_sound.clone(),
                outline: item_outline.clone(),
                shadow: item_shadow.clone(),
                captures: item_captures.clone(),
                #[cfg(windows)]
                compatible: item_compatible.clone(),
                autostart: item_autostart.clone(),
                edges: edge_items,
                fades: fade_items,
                toys: toy_items,
                skins: skin_items,
                sizes: size_items,
                speeds: speed_items,
            };

            // Sync ALL restored preferences from overlay immediately on launch so every tray checkmark is accurate!
            let (prefs_handle, checks_init) = (handle.clone(), checks.clone());
            app.listen("overlay-init-prefs", move |event| {
                if let Ok(val) = serde_json::from_str(event.payload()) {
                    apply_prefs(&prefs_handle, &checks_init, &val);
                }
                #[cfg(windows)]
                {
                    modes::page_is_ready(&prefs_handle, event.payload());
                    if !PET_VISIBLE.load(Ordering::Relaxed) {
                        tell_pet(&prefs_handle, "pet-toggle", false); // paused while it switched modes
                    }
                }
            });
            #[cfg(windows)]
            {
                if let Some(prefs) = prefs {
                    apply_prefs(&handle, &checks, &serde_json::to_value(prefs)?);
                }
                let prefs_handle = handle.clone();
                app.listen("overlay-save-prefs", move |event| modes::save_page_prefs(&prefs_handle, event.payload()));
            }

            // Sync tray icon, tooltip & Hide Pet checkmark whenever the cat scurries off-screen or back in
            let tray_state_handle = handle.clone();
            let checks_hidden = checks.clone();
            app.listen("overlay-cat-hidden", move |event| {
                if let Ok(hidden) = serde_json::from_str::<bool>(event.payload()) {
                    update_tray_hidden_visual(&tray_state_handle, hidden);
                    checks_hidden.set_hidden(hidden);
                }
            });

            // Global pause/resume shortcut: Ctrl+Alt+C (Win) / Ctrl+Option+Cmd+C (macOS)
            #[cfg(target_os = "macos")]
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER), Code::KeyC);
            #[cfg(not(target_os = "macos"))]
            let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyC);

            let sc_handle = handle.clone();
            let checks_sc = checks.clone();
            let _ = app.global_shortcut().on_shortcut(shortcut, move |_app, _sc, event| {
                if event.state == ShortcutState::Pressed {
                    toggle_pet(&sc_handle, &checks_sc);
                }
            });

            // What you set once and then leave alone
            let more_submenu = Submenu::with_items(app, "More", true, &[&item_outline, &item_shadow, &item_captures])?;
            #[cfg(windows)]
            more_submenu.append(&item_compatible)?;
            let menu = Menu::with_items(
                app,
                &[
                    &char_submenu,
                    &size_submenu,
                    &speed_submenu,
                    &toy_submenu,
                    &item_sound,
                    &PredefinedMenuItem::separator(app)?,
                    &item_hide,
                    &edge_submenu,
                    &fade_submenu,
                    &item_toggle,
                    &PredefinedMenuItem::separator(app)?,
                    &more_submenu,
                    &item_autostart,
                    &item_quit,
                ],
            )?;

            let checks_menu = checks.clone();
            TrayIconBuilder::with_id("main-tray")
                .icon(build_tray_icon_image(false))
                .tooltip(tray_tip())
                .menu(&menu)
                .show_menu_on_left_click(true) // either click opens the menu, and neither hides the pet
                .on_menu_event(move |app, event| {
                    let id = event.id.as_ref();
                    if id == "hide_cat" {
                        // Overlay responds with overlay-cat-hidden to keep icon + checkmark synced
                        tell_pet(app, "tray-toggle-hide-cat", true);
                    } else if let Some(edge_id) = id.strip_prefix("edge:") {
                        set_hide_edge(app, &checks_menu, edge_id);
                        tell_pet(app, "tray-set-hide-edge", edge_id);
                    } else if let Some((time, how)) = id.strip_prefix("fade:").and_then(|fade| fade.split_once(':')) {
                        checks_menu.set_fade(time, how);
                        tell_pet(app, "tray-set-fade", (time, how));
                    } else if id == "toggle" {
                        toggle_pet(app, &checks_menu);
                    } else if id == "sound" {
                        let next = !SOUND_ENABLED.load(Ordering::Relaxed);
                        SOUND_ENABLED.store(next, Ordering::Relaxed);
                        checks_menu.set_sound(next);
                        tell_pet(app, "tray-toggle-sound", next);
                    } else if let Some(toy_id) = id.strip_prefix("toy:") {
                        HIDE_OS_CURSOR_WANTED.store(toy_id != "none", Ordering::Relaxed);
                        sync_os_cursor_visibility();
                        checks_menu.set_toy(toy_id);
                        tell_pet(app, "tray-set-cursor-toy", toy_id);
                    } else if id == "shadow" {
            let next = !PET_SHADOW.load(Ordering::Relaxed);
            PET_SHADOW.store(next, Ordering::Relaxed);
            checks_menu.set_shadow(next);
            tell_pet(app, "tray-toggle-shadow", next);
        } else if id == "captures" {
                        let next = !SHOW_IN_CAPTURES.load(Ordering::Relaxed);
                        show_in_captures(app, next);
                        checks_menu.set_captures(next);
                        tell_pet(app, "tray-toggle-captures", next);
                    } else if id == "outline" {
                        let next = !STICKER_OUTLINE.load(Ordering::Relaxed);
                        STICKER_OUTLINE.store(next, Ordering::Relaxed);
                        checks_menu.set_outline(next);
                        tell_pet(app, "tray-toggle-outline", next);
                    } else if id == "compatible" {
                        #[cfg(windows)]
                        {
                            let next = !modes::is_compatible();
                            let possible = !next || modes::has_web_view();
                            checks_menu.set_compatible(next && possible);
                            if possible {
                                modes::switch(app, next);
                            } else {
                                modes::explain("Compatibility Mode needs Microsoft Edge WebView2, which isn't on this PC.");
                            }
                        }
                    } else if id == "autostart" {
                        let next = !autostart::is_enabled();
                        let _ = autostart::set_enabled(next);
                        checks_menu.set_autostart(autostart::is_enabled());
                    } else if id == "quit" {
                        os_cursor::restore_os_cursor();
                        app.exit(0);
                    } else if let Some(skin_id) = id.strip_prefix("skin:") {
                        checks_menu.set_skin(skin_id);
                        tell_pet(app, "tray-select-skin", skin_id);
                    } else if let Some(sz) = id.strip_prefix("size:") {
                        if let Ok(scale_f) = sz.parse::<f64>() {
                            checks_menu.set_scale(scale_f);
                            tell_pet(app, "tray-set-scale", scale_f);
                        }
                    } else if let Some(sp) = id.strip_prefix("speed:") {
                        if let Ok(speed_f) = sp.parse::<f64>() {
                            checks_menu.set_speed(speed_f);
                            tell_pet(app, "tray-set-speed", speed_f);
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Cursor Paws desktop app");

    app.run(|_app_handle, event| match event {
        RunEvent::Exit => os_cursor::restore_os_cursor(),
        // The page closes when you leave Compatibility Mode, and the pet's own windows are none that Tauri knows of
        #[cfg(windows)]
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        _ => {}
    });
}
