# Cursor Paws

[![License: MIT](https://img.shields.io/badge/License-MIT-f3c436.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS-2b2b30.svg)](#download--install)
[![Build](https://github.com/MihCWats/cursor-paws/actions/workflows/build.yml/badge.svg)](https://github.com/MihCWats/cursor-paws/actions/workflows/build.yml)

A lightweight, cross-platform animated desktop pet & custom cursor companion for **Windows** and **macOS**—built from scratch with its own 3D-projected plush engine and procedural sound synthesizer, in a tiny **~5.3 MB Tauri v2 (Rust)** app.

<p align="center">
  <img src="https://github.com/user-attachments/assets/f2f3072c-2c8b-4913-8163-2f8dd6fa9aa2" alt="Cursor Paws — Live Demo" width="100%" />
</p>

---

## Download & Install

Grab the latest pre-built binaries from [**GitHub Releases**](https://github.com/MihCWats/cursor-paws/releases):

- **Windows 10 / 11:**
  - **Portable (`cursor-paws-portable-windows-x64.exe`, ~5.3 MB):** No installer required—download and double-click to run! Only the optional Compatibility Mode needs Microsoft Edge WebView2 (pre-installed on Windows 11 and updated Windows 10).
  - **Installer (`.msi` / `-setup.exe`):** Standard Windows installer (also installs WebView2 automatically if missing).
  - **PC with an ARM processor (such as Snapdragon)?** Take the files with `arm64` in their name.
- **macOS:**
  - **Disk Image (`.dmg`, for Apple Silicon and Intel):** Drag `Cursor Paws.app` into Applications and launch. Uses Apple's built-in WKWebView with zero external dependencies.

---

## Highlights

- **11 Handcrafted 3D Plush Characters**
  - `Orange Tabby` *(default)*, `Black Cat`, `Tuxedo Cat`, `Calico Cat`, `Siamese Cat`, `Grey Tabby`, `Fox`, `Bunny`, `Bear`, `Puppy`, and `Santa Paws`—each with species-specific ears, continuous tapered spline tails, coat markings, and synthesized voices.
- **Custom Cursors (Default: Red Laser Dot)**
  - **Red Laser Dot:** Glowing red dot with a tapering streak behind fast moves. It fills up while you hold a button, sends out a ring when you let go, and dims right before your pet falls asleep.
  - **Character-Matched Cat Paw:** Plush paw centered right on the click hotspot, matching your active pet's fur, toe beans, and contrast rim. It floats over the screen, presses down as you click, grabs as you drag, and swipes as you scroll.
  - **Shows What's Under It (Windows):** Both change over links, text, and window edges, and step aside when an app brings its own pointer or hides it, like a video player does.
  - **Keeps Up With Your Hand:** Drawn at your screen's own refresh rate while you move.
  - **Normal Pointer:** Keep your standard OS cursor anytime.
- **Expressive 3D Procedural Reactions**
  - Move & Chase (`Walk` / `Run`), Left / Right / Middle Click (`Left Paw`, `Right Paw`, `Bear-Hug Both Paws`), Drag (`Drag` with both front paws hooked over the pointer while the hind legs trot along), Scroll Wheel (`Somersault`: one notch rocks it, a few tip it over, fast scrolling sends it rolling), Petting (`Purr & Hearts`: stroke back and forth over it and it stomps its feet happily, faster and with more purring the longer you go on), Hard Shake / Fast Circles (`Spin & Fall` with orbiting stars & vertigo spiral eyes), and Idle (`Sit` → `Lie Down` → `Sleep` with a `64px` anti-bump wake deadzone), and Waking (a stretch and a yawn if you're gentle, a startled hop if you click or flick the pointer away).
- **Quick Hide & Scurry (Mouse-Only, Zero App Conflicts)**
  - **Double-bump the top screen edge** (or pick **Hide Pet** in the tray menu) to send your pet off-screen: it crouches, wiggles and dashes away—your pointer smoothly switches to a crisp high-contrast white dot so it stays easy to see on dark & light apps. Double-bump again to call your pet back: it peeks in over the edge, looks around and hops in!
  - **Leaves films alone (Windows):** when a full-screen video or game hides the mouse, your pet slips away without a sound. Pausing or skipping doesn't bring it back: it waits until you leave full screen or really use the mouse again.
  - **Fades when you want it to:** with **Fade Pet** in the tray menu, your pet turns see-through or hides completely while you type, so you can read the text under it, or once it has fallen asleep. It's back as soon as you use the mouse. Both are off by default.
- **Multi-Monitor, Launch at Startup & Ultra-Low CPU**
  - Automatically follows your cursor across multiple displays (including mixed DPI scaling).
  - **Drawn without a web view (Windows):** the app draws your pet itself, in two small windows just big enough for the pet and its pointer. On our test PC that took about a third of the CPU of the web view: 14% instead of 43% of one core while the mouse moves, 3% instead of 10% while the pet sleeps, and about 3.5 MB of memory instead of about 120 MB, as Task Manager counts it.
  - **Compatibility Mode (Windows):** shows your pet in a web view instead, as on macOS. It looks the same but uses more CPU. If Cursor Paws ever crashes, it restarts in this mode by itself and tells you.
  - Adaptive FPS: your screen's refresh rate while the pointer moves → `60fps` active → `30fps` idle → `15fps` asleep, `8fps` if it's faded → `0fps` paused.
  - Standardized system tray / menu bar checkmarks for every active option: Pet Size (`Tiny 50%` → `Giant 210%`, default `Big 145%`), Follow Speed (`Chill`–`Turbo`), Cursor mode, Sound Effects (on by default), Double-Bump to Hide (which screen edge, or off), Fade Pet (while typing, while asleep), and Launch at Startup. The ones you rarely change are under **More**: White Outline, Pet Shadow, Show in Screenshots and Screen Sharing (off by default, so your captures stay clean), and Compatibility Mode (Windows).

<p align="center">
  <img src="assets/showcase-characters.png" alt="Cursor Paws — 11 Handcrafted 3D Characters and Matching Paw Cursors" width="100%" />
</p>

<p align="center">
  <img src="assets/showcase-reactions.png" alt="Cursor Paws — Desktop Reactions Showcase" width="100%" />
</p>

---

## Controls & Shortcuts

| Action | How |
| --- | --- |
| **Hide / Summon Pet** | Double-bump the **top screen edge** (configurable: Top / Left / Right / Off) or **Hide Pet** in the tray menu |
| **Pause / Resume All** | `Ctrl+Alt+C` (Windows) / `Ctrl+Option+Cmd+C` (macOS) or Tray menu |
| **Options & Characters** | **Click** the system tray / menu bar cat icon (either button) |
| **Scroll Somersault** | Scroll the mouse wheel; the faster you scroll, the faster it rolls (scroll the other way to roll backward) |
| **Petting** | Stroke gently back and forth over your pet, about four times; keep going and it purrs more, stop and it asks for more |
| **Spin & Fall** | Fast shake/circles (2× in 5s, 20s cooldown) |

---

## Security, Privacy & SmartScreen FAQ

- **100% offline & zero telemetry:** Cursor Paws makes zero network requests, collects zero data, and stores preferences solely in local app storage.
- **Why does Windows use a mouse hook & cursor API?**
  - Pointer position, shape, and clicks use lightweight `GetCursorPos` / `GetCursorInfo` / `GetAsyncKeyState` polling. A tiny `WH_MOUSE_LL` hook counts the scroll wheel, notes when the mouse moved to keep the pointer smooth, and wakes the polling. It never blocks input.
  - To fade while you type, it only asks the system when the last input happened (`GetLastInputInfo`), or on macOS how many keys were pressed. It never sees which keys.
  - Custom cursor modes (`Red Laser Dot` / `Cat Paw`) temporarily replace standard OS cursors via `SetSystemCursor`, intentionally keep `OCR_CROSS` visible, auto-suspend during Windows Snipping Tool (`Win+Shift+S`), and always restore your system cursor on pause, quit, or panic.
- **Unsigned binary notice (Windows SmartScreen / macOS Gatekeeper):**
  - Pre-built open-source releases are currently unsigned, so Windows may show *"Windows protected your PC"* (**More info → Run anyway**) and macOS may ask you to allow the app in **System Settings → Privacy & Security**.
  - Every release includes SHA-256 checksums, and you can inspect every line of code or build from source in minutes below.

---

## Build from Source

Requires **Rust** (stable) and **Python 3** (no Node.js/npm required—the frontend is zero-bundler ES modules).

```bash
# 1. Generate app icons and bundle the overlay frontend into dist/
python scripts/generate_icons.py
python scripts/prepare_dist.py

# 2. Build the standalone ~5.3 MB release executable
cargo build --release --manifest-path src-tauri/Cargo.toml
```

The binary is output to `src-tauri/target/release/cursor-paws.exe` (Windows) or `src-tauri/target/release/cursor-paws` (macOS).

To build native installers (`.msi` / `.exe` / `.dmg`):

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build
```

---

## Contributing

Contributions, new animal/character skins, animations, Linux support, and bug reports are very welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

## License

MIT — see [LICENSE](LICENSE).
