# Contributing to Cursor Paws

Thanks for your interest in contributing to **Cursor Paws**! Whether you want to design a new pet skin, add a fun animation, fix a bug, or help bring native support to Linux, PRs and ideas are always welcome.

## Architecture Overview

Cursor Paws intentionally has **zero frontend build tools or npm dependencies**—just clean ES modules and a tiny Tauri v2 (Rust) app.

The pet exists twice: in Rust (`src-tauri/src/pet/`), which is what Windows shows, and as a web page (`src/`), which macOS and Compatibility Mode show. Both look, move and sound the same, so please change both:

```text
├── overlay.html            # Frameless click-through desktop overlay entry point
├── src/                    # The pet as a web page (macOS & Compatibility Mode)
│   ├── overlay.js          # Desktop overlay state machine, dirty-rect renderer & edge double-bump logic
│   ├── audio/synth.js      # Plays the sounds, and lets the audio engine sleep in between
│   ├── audio/voices.js     # Makes every sound from scratch: meows, purring, paws & snoring
│   └── engine/
│       ├── math3d.js       # 3D Euler rotations, isometric projection, easing
│       ├── skeleton.js     # Multi-species 3D articulated rig & pose blending
│       ├── animations.js   # Procedural animation clips
│       ├── roll.js         # Scroll somersault
│       ├── petting.js      # Notices strokes, purring & stomping
│       ├── wake.js         # Stretching, or jumping awake
│       ├── hiding.js       # Dashing off-screen & peeking back in
│       ├── renderer.js     # Plush 2D Canvas renderer, accessories & FX
│       ├── pointers.js     # Laser dot, paw & plain dot: motion, presses & what is under them
│       ├── paw_cursor.js   # Character-matched sculpted paw cursor renderer
│       └── skins.js        # Built-in 11 handcrafted plush characters
├── src-tauri/
│   ├── tauri.conf.json     # Tauri v2 window & bundle configuration
│   └── src/
│       ├── main.rs         # System tray menus, checkmarks, hotkeys, overlay HWND setup
│       ├── mouse_hook.rs   # Low-CPU global cursor/click/scroll/app-open & multi-monitor tracking
│       ├── os_cursor.rs    # Safe OS cursor hide/restore with Snipping Tool, UAC & panic safety
│       ├── cursor_guard.rs # Windows helper that restores the cursor if the pet is force-closed, and restarts it after a crash
│       ├── autostart.rs    # Zero-dep Launch at Startup (Windows Registry / macOS LaunchAgent)
│       ├── modes.rs        # Which of the two shows the pet, saved settings & what happens after a crash (Windows)
│       └── pet/            # The pet without a web view (Windows)
│           ├── stage.rs    # Its two see-through windows & when to draw the next frame
│           ├── brain.rs    # What it does, like overlay.js
│           ├── look.rs     # Draws it, like renderer.js (with hat.rs, fx.rs & letters.rs)
│           ├── hand.rs     # Laser dot, paw & plain dot, like pointers.js (with paw.rs)
│           ├── speaker.rs  # Plays the sounds made in voices.rs
│           └── ...         # skeleton, clips (animations.js), skins, roll, petting, wake & hiding, like in src/engine
└── scripts/
    ├── demo/               # Records the README demo (MP4 + GIF) & pictures from the real app code
    ├── generate_icons.py   # Procedural icon generator (PNG/ICO/ICNS)
    └── prepare_dist.py     # Copies overlay frontend assets into dist/ for Tauri
```

## Local Development

```bash
python scripts/generate_icons.py
python scripts/prepare_dist.py
cargo build --release --manifest-path src-tauri/Cargo.toml
```

Run `src-tauri/target/release/cursor-paws.exe` (Windows) or `src-tauri/target/release/cursor-paws` (macOS).

## Ideas for Great First PRs

- **New Characters / Species:** Add an entry to `SKINS` in `src/engine/skins.js` and `src-tauri/src/pet/skins.rs` (and `CHARACTERS` in `src-tauri/src/main.rs`), plus optional custom ear/tail shapes in `skeleton.js` & `renderer.js` and in `skeleton.rs` & `look.rs`.
- **Linux Desktop Support:** Implement X11 / Wayland global pointer & click-through overlay hooks in `mouse_hook.rs` and `os_cursor.rs`.
- **New Animations or Interactions:** Add a clip to `CLIPS` in `src/engine/animations.js` and wire it in `src/overlay.js`, then do the same in `clips.rs` and `brain.rs`.

## Guidelines

- **Keep CPU & memory low:** The web page uses dirty-rect clearing (`prevCatRect`, `prevCursorRect`), the Rust pet uses windows no bigger than what they show, and both use adaptive FPS—avoid full-screen per-frame redraws or unbounded particle arrays.
- **Cursor safety first:** Any changes to `os_cursor.rs` must guarantee the system cursor is restored on exit, pause, Snipping Tool activation, UAC prompts, panic, and force-close.
- **Original work only:** All code, artwork, and synthesized audio must be original and compatible with the MIT License.
