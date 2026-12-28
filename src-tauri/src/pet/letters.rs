//! The words in the speech bubble, traced from Arial Black, which every Windows has.

use super::canvas::{Canvas, Ink, Rgba};
use std::collections::HashMap;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPath, CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, EndPath, GetPath, GetTextExtentPoint32W,
    GetTextMetricsW, SelectObject, SetBkMode, TextOutW, PT_BEZIERTO, PT_CLOSEFIGURE, PT_LINETO, PT_MOVETO, TEXTMETRICW,
    TRANSPARENT,
};

const EM: f64 = 1000.0; // the size they are traced at

/// The points of a word and what each one is, with the middle of the word at 0, 0.
type Outline = Vec<(f64, f64, u8)>;

unsafe fn trace(word: &str) -> Outline {
    let text: Vec<u16> = word.encode_utf16().collect();
    let face: Vec<u16> = "Arial Black\0".encode_utf16().collect();
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    let font = CreateFontW(-EM as i32, 0, 0, 0, 900, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
    let before = SelectObject(dc, font);
    let mut size = SIZE { cx: 0, cy: 0 };
    let mut metrics: TEXTMETRICW = std::mem::zeroed();
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
    GetTextMetricsW(dc, &mut metrics);
    SetBkMode(dc, TRANSPARENT as i32); // only the letters, not the box around them
    BeginPath(dc);
    TextOutW(dc, 0, 0, text.as_ptr(), text.len() as i32);
    EndPath(dc);
    let count = GetPath(dc, std::ptr::null_mut(), std::ptr::null_mut(), 0).max(0) as usize;
    let mut points = vec![POINT { x: 0, y: 0 }; count];
    let mut kinds = vec![0u8; count];
    GetPath(dc, points.as_mut_ptr(), kinds.as_mut_ptr(), count as i32);
    SelectObject(dc, before);
    DeleteObject(font);
    DeleteDC(dc);
    // Centred like the page did: halfway up the box of the font, squeezed to its size
    let (ascent, descent) = (metrics.tmAscent as f64, metrics.tmDescent as f64);
    let middle = ascent - (ascent - descent) / 2.0 * EM / (ascent + descent);
    let half = size.cx as f64 / 2.0;
    points.iter().zip(kinds).map(|(p, kind)| (p.x as f64 - half, p.y as f64 - middle, kind)).collect()
}

/// Writes a word around the middle, `down` below it.
pub fn write(c: &mut Canvas, word: &'static str, size: f64, down: f64, color: Rgba) {
    static KNOWN: Mutex<Option<HashMap<&'static str, Outline>>> = Mutex::new(None);
    let Ok(mut known) = KNOWN.lock() else { return };
    let outline = known.get_or_insert_with(HashMap::new).entry(word).or_insert_with(|| unsafe { trace(word) });
    let k = size / EM;
    let at = |i: usize| (outline[i].0 * k, outline[i].1 * k + down);
    c.begin();
    let mut i = 0;
    while i < outline.len() {
        let kind = outline[i].2 as u32;
        let (x, y) = at(i);
        match kind & !PT_CLOSEFIGURE {
            PT_MOVETO => c.move_to(x, y),
            PT_LINETO => c.line_to(x, y),
            PT_BEZIERTO if i + 2 < outline.len() => {
                let ((x2, y2), (x3, y3)) = (at(i + 1), at(i + 2));
                c.curve_to(x, y, x2, y2, x3, y3);
                i += 2;
            }
            _ => {}
        }
        if outline[i].2 as u32 & PT_CLOSEFIGURE != 0 {
            c.close();
        }
        i += 1;
    }
    c.fill(&Ink::Flat(color));
}
