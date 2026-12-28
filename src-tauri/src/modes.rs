//! The two ways the pet can be shown. Normally the app draws it by itself. In Compatibility Mode a page in a web view does,
//! which takes about three times the CPU. Only one of them runs at a time, and both use the same settings. On a Mac there
//! is only the page so far.

use crate::cursor_guard;
use crate::pet::{brain::Prefs, stage};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows_sys::Win32::Foundation::HWND;

static COMPATIBLE: AtomicBool = AtomicBool::new(false);
static IMPORTING: AtomicBool = AtomicBool::new(false); // the page is only there to tell its settings
static OVERLAY: AtomicIsize = AtomicIsize::new(0); // the window of the page
static PAGE_READY: AtomicBool = AtomicBool::new(false);

pub fn is_compatible() -> bool {
    COMPATIBLE.load(Ordering::Relaxed)
}

/// Compatibility Mode needs Microsoft Edge WebView2. Some older PCs don't have it, and the pet runs there without it.
pub fn has_web_view() -> bool {
    tauri::webview_version().is_ok()
}

/// The windows with the pet and with its pointer, once they are there. The page shows both in one.
pub fn windows() -> Option<(HWND, HWND)> {
    if !is_compatible() {
        return stage::windows();
    }
    let page = OVERLAY.load(Ordering::Relaxed) as HWND;
    (!page.is_null() && PAGE_READY.load(Ordering::Relaxed)).then_some((page, page))
}

pub fn set_page_window(hwnd: HWND) {
    OVERLAY.store(hwnd as isize, Ordering::Relaxed);
}

fn prefs_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join("prefs.json"))
}

fn saved_prefs(app: &AppHandle) -> Option<Prefs> {
    let text = std::fs::read_to_string(prefs_file(app)?).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_prefs(app: &AppHandle, prefs: &Prefs) {
    let prefs = Prefs { compatibility: is_compatible(), ..prefs.clone() };
    if let (Some(file), Ok(text)) = (prefs_file(app), serde_json::to_string_pretty(&prefs)) {
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, text);
    }
}

/// The page has started and tells its settings. From now on it shows the pet, unless they are all we wanted from it.
pub fn page_is_ready(app: &AppHandle, prefs: &str) {
    if is_compatible() {
        PAGE_READY.store(true, Ordering::Relaxed);
        save_page_prefs(app, prefs);
    } else {
        finish_import(app, serde_json::from_str(prefs).ok());
    }
}

/// Keeps a copy of the page's settings.
pub fn save_page_prefs(app: &AppHandle, prefs: &str) {
    if let Ok(prefs) = serde_json::from_str(prefs) {
        if is_compatible() {
            save_prefs(app, &prefs);
        }
    }
}

/// Shows the pet the way it was last time. Returns the settings if the page doesn't tell them.
pub fn start(app: &AppHandle) -> tauri::Result<Option<Prefs>> {
    let saved = saved_prefs(app);
    let crashed = cursor_guard::is_after_crash();
    let compatible = saved.as_ref().is_some_and(|prefs| prefs.compatibility);
    if crashed && (compatible || !has_web_view()) {
        std::process::exit(0); // there is nothing left to fall back to
    }
    if crashed || compatible && has_web_view() {
        COMPATIBLE.store(true, Ordering::Relaxed);
        crate::open_page(app, saved.and_then(|prefs| serde_json::to_string(&prefs).ok()), true)?;
        if crashed {
            explain(
                "Cursor Paws had a problem and is now in Compatibility Mode.\n\n\
                 Your pet looks the same, but uses more CPU. You can switch back in the tray menu, under More.",
            );
        }
        return Ok(None);
    }
    // Up to 3.3 the settings were only kept by the page, so the first time it has to tell them
    if saved.is_none() && has_page_data(app) && has_web_view() {
        IMPORTING.store(true, Ordering::Relaxed);
        if crate::open_page(app, None, false).is_ok() {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(10));
                finish_import(&app, None); // it never answered
            });
            return Ok(None);
        }
        IMPORTING.store(false, Ordering::Relaxed);
    }
    let prefs = saved.unwrap_or_default();
    show_stage(app, prefs.clone());
    Ok(Some(prefs))
}

fn has_page_data(app: &AppHandle) -> bool {
    app.path().app_local_data_dir().is_ok_and(|dir| dir.join("EBWebView").is_dir())
}

fn finish_import(app: &AppHandle, prefs: Option<Prefs>) {
    if !IMPORTING.swap(false, Ordering::Relaxed) {
        return;
    }
    let app = app.clone();
    // Not on the main thread, which has to close the window meanwhile
    std::thread::spawn(move || {
        if let Some(prefs) = &prefs {
            save_prefs(&app, prefs);
        }
        close_page(&app);
        show_stage(&app, prefs.unwrap_or_default());
    });
}

fn show_stage(app: &AppHandle, prefs: Prefs) {
    std::thread::spawn(cursor_guard::start); // it also starts the app again if that crashes
    stage::start(app.clone(), prefs, crate::PET_VISIBLE.load(Ordering::Relaxed));
}

fn close_page(app: &AppHandle) {
    set_page_window(std::ptr::null_mut());
    if let Some(page) = app.get_webview_window("overlay") {
        let _ = page.destroy();
    }
}

/// Changes to the other way while the app runs.
pub fn switch(app: &AppHandle, compatible: bool) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let app = app.clone();
    // Not on the main thread, which has to make and close the window meanwhile
    std::thread::spawn(move || {
        let _turn = ONE_AT_A_TIME.lock();
        if compatible == is_compatible() || IMPORTING.load(Ordering::Relaxed) {
            return;
        }
        let prefs = saved_prefs(&app).unwrap_or_default();
        PAGE_READY.store(false, Ordering::Relaxed);
        COMPATIBLE.store(compatible, Ordering::Relaxed);
        save_prefs(&app, &prefs);
        if compatible {
            stage::stop();
            for _ in 0..100 {
                if app.get_webview_window("overlay").is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20)); // still closing
            }
            let _ = crate::open_page(&app, serde_json::to_string(&prefs).ok(), true);
        } else {
            close_page(&app);
            show_stage(&app, prefs);
        }
        let _ = app.emit("overlay-cat-hidden", false); // it starts out on the screen
    });
}

/// Shows a message, and doesn't wait until it is read.
pub fn explain(text: &'static str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Cursor Paws"));
    std::thread::spawn(move || unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
    });
}
