"""Generates crisp Orange Tabby PNG & ICO app icons for Cursor Paws (Windows + macOS) with zero external deps."""
import math
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"


def make_png(width, height, rgba_bytes):
    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    raw = bytearray()
    stride = width * 4
    for y in range(height):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    denom = bax * bax + bay * bay
    h = 0.0 if denom == 0.0 else max(0.0, min(1.0, (pax * bax + pay * bay) / denom))
    return math.hypot(pax - bax * h, pay - bay * h)


def sd_triangle(px, py, ax, ay, bx, by, cx, cy):
    # Signed distance to triangle (negative inside, positive outside)
    d1 = sd_segment(px, py, ax, ay, bx, by)
    d2 = sd_segment(px, py, bx, by, cx, cy)
    d3 = sd_segment(px, py, cx, cy, ax, ay)
    d = min(d1, d2, d3)

    e1 = (px - bx) * (ay - by) - (ax - bx) * (py - by)
    e2 = (px - cx) * (by - cy) - (bx - cx) * (py - cy)
    e3 = (px - ax) * (cy - ay) - (cx - ax) * (py - ay)
    has_neg = (e1 < 0) or (e2 < 0) or (e3 < 0)
    has_pos = (e1 > 0) or (e2 > 0) or (e3 > 0)
    inside = not (has_neg and has_pos)
    return -d if inside else d


def smin(a, b, k):
    h = max(k - abs(a - b), 0.0) / k
    return min(a, b) - h * h * k * 0.25


def sample_orange_tabby(x, y):
    # Head ellipse centered slightly low so tall cat ears sit balanced in frame
    hx = x / 0.78
    hy = (y - 0.16) / 0.65
    # Approximate Euclidean signed distance for ellipse
    k0 = math.hypot(hx, hy)
    if k0 == 0.0:
        d_head = -0.65
    else:
        k1 = math.hypot(hx / 0.78, hy / 0.65)
        d_head = k0 * (k0 - 1.0) / k1

    # Rounded pointed cat ears seamlessly blended into the head (smooth continuous silhouette)
    ax = abs(x)
    d_ear = sd_triangle(ax, y, 0.67, 0.02, 0.61, -0.82, 0.11, -0.34) - 0.055

    # Smooth union of head and ears
    d_cat = smin(d_head, d_ear, 0.09)
    if d_cat > 0.0:
        return (0.0, 0.0, 0.0, 0.0)

    # Warm Orange Tabby base coat (#eb8224) with subtle plush top-to-bottom shading
    t_grad = max(0.0, min(1.0, (y + 0.75) / 1.55))
    r = 247.0 * (1.0 - t_grad) + 218.0 * t_grad
    g = 158.0 * (1.0 - t_grad) + 109.0 * t_grad
    b = 72.0 * (1.0 - t_grad) + 22.0 * t_grad

    # Subtle darker warm rim near silhouette edge for crispness on both light & dark taskbars
    if d_cat > -0.045:
        edge_t = (d_cat + 0.045) / 0.045
        r = r * (1.0 - 0.13 * edge_t)
        g = g * (1.0 - 0.15 * edge_t)
        b = b * (1.0 - 0.17 * edge_t)

    # Peachy-pink inner ears (#f4a999)
    d_inner_ear = sd_triangle(ax, y, 0.53, -0.12, 0.54, -0.66, 0.24, -0.36) - 0.028
    if d_inner_ear <= 0.0:
        r, g, b = 244.0, 169.0, 153.0

    # Classic Orange Tabby forehead stripes (#b84e10)
    stripe_c = sd_segment(x, y, 0.0, -0.50, 0.0, -0.21) < 0.048
    stripe_s = sd_segment(ax, y, 0.17, -0.47, 0.14, -0.23) < 0.042
    # Two subtle cheek tabby stripes on each side
    cheek_1 = sd_segment(ax, y, 0.55, 0.21, 0.76, 0.16) < 0.036
    cheek_2 = sd_segment(ax, y, 0.53, 0.35, 0.73, 0.34) < 0.035
    if stripe_c or stripe_s or cheek_1 or cheek_2:
        r, g, b = 184.0, 78.0, 16.0

    # Cute rosy-pink button nose (#e07b72) matching the 3D Orange Tabby face
    nx = x / 0.095
    ny = (y - 0.31) / 0.068
    if nx * nx + ny * ny <= 1.0:
        r, g, b = 224.0, 123.0, 114.0

    # Glossy dark espresso eyes (#1e1107) with bright white specular catchlights
    for ex in (-0.30, 0.30):
        ey = 0.15
        d_eye = math.hypot((x - ex) / 0.155, (y - ey) / 0.175)
        if d_eye < 1.0:
            r, g, b = 30.0, 17.0, 8.0
            # Main upper-left catchlight
            if math.hypot(x - (ex - 0.048), y - (ey - 0.055)) < 0.052:
                r, g, b = 255.0, 255.0, 255.0
            # Tiny lower-right secondary sparkle
            elif math.hypot(x - (ex + 0.048), y - (ey + 0.055)) < 0.022:
                r, g, b = 255.0, 250.0, 240.0

    return (r, g, b, 255.0)


def render_cat_icon(size, ss=4):
    buf = bytearray(size * size * 4)
    inv_ss = 1.0 / (ss * ss)
    offsets = [(i + 0.5) / ss for i in range(ss)]

    for py in range(size):
        for px in range(size):
            ar = ag = ab = aa = 0.0
            for oy in offsets:
                y = (py + oy) / size * 2.0 - 1.0
                for ox in offsets:
                    x = (px + ox) / size * 2.0 - 1.0
                    r, g, b, a = sample_orange_tabby(x, y)
                    if a > 0.0:
                        ar += r * a
                        ag += g * a
                        ab += b * a
                        aa += a
            idx = (py * size + px) * 4
            if aa > 0.0:
                buf[idx] = min(255, int(round(ar / aa)))
                buf[idx + 1] = min(255, int(round(ag / aa)))
                buf[idx + 2] = min(255, int(round(ab / aa)))
                buf[idx + 3] = min(255, int(round(aa * inv_ss)))
    return bytes(buf)


def make_ico(png_entries):
    # ICONDIR header + entries + embedded PNG images
    count = len(png_entries)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = bytearray()
    payload = bytearray()
    for sz, png_data in png_entries:
        w = 0 if sz >= 256 else sz
        h = 0 if sz >= 256 else sz
        entries.extend(struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, len(png_data), offset))
        payload.extend(png_data)
        offset += len(png_data)
    return header + bytes(entries) + bytes(payload)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    ico_entries = []
    for sz, name in [
        (32, "32x32.png"),
        (128, "128x128.png"),
        (256, "128x128@2x.png"),
        (256, "icon.png"),
    ]:
        # Higher supersampling at 32px so small tray/taskbar icons are razor-sharp
        ss = 6 if sz <= 32 else 4
        rgba = render_cat_icon(sz, ss=ss)
        png = make_png(sz, sz, rgba)
        (OUT / name).write_bytes(png)
        if name != "128x128@2x.png":
            ico_entries.append((sz, png))

    (OUT / "icon.ico").write_bytes(make_ico(ico_entries))
    print(f"Generated Orange Tabby icons in {OUT}")


if __name__ == "__main__":
    main()
