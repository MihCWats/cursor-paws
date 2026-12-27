"""Records the README demo from the real app code: an MP4 (1080p60) and a looping GIF.

    python scripts/demo/record.py [output folder]
    python scripts/demo/record.py --pictures        (redraws the two pictures in assets/)

stage.html runs src/overlay.js on a virtual clock and plays the scenes frame by frame, so nothing is
dropped however slow the computer is. Needs Python with Pillow and numpy, and Edge or Chrome (which encodes the video).
"""
import http.server
import io
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import urllib.parse
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
NAME = "cursor-paws-demo"
BROWSERS = [
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
]
# Lets the stage swap the pet's coat without a meow, arm the two-step shake, and move everything back into view between
# two scenes. Only added to the copy that is served here; the app itself is untouched.
HANDLE = b"""
window.__demo = {
  cat, pointer, report,
  hidden: () => catHideState === 'hidden',
  setSkin(id) { skin = normalizeSkin(getSkin(id)); },
  armShake() { fallPrimeAt = performance.now() - 1000; },
  shift(dx, dy) {
    for (const p of [cat, pointer, noticed, hand, ...hand.streak]) { p.x += dx; p.y += dy; }
    report.fromX += dx;
    report.fromY += dy;
    shakeHistory.length = 0;
    strokes = createStrokes();
  },
};
"""


class Take:
    """Everything one run of the stage sends back."""

    def __init__(self):
        self.pieces, self.config, self.error, self.scenes = {}, None, None, []
        self.finished = threading.Event()

    @property
    def frames(self):
        return [data for _, (_, data) in sorted(self.pieces.items())]

    @property
    def chunks(self):
        return [piece for _, piece in sorted(self.pieces.items())]


class Server(http.server.ThreadingHTTPServer):
    request_queue_size = 64

    def handle_error(self, request, client_address):
        if not isinstance(sys.exc_info()[1], ConnectionError):  # the browser hangs up when it is closed
            super().handle_error(request, client_address)


def make_handler(take):
    class Handler(http.server.SimpleHTTPRequestHandler):
        protocol_version = "HTTP/1.1"  # one connection for all frames instead of thousands
        extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".js": "text/javascript"}

        def __init__(self, *args):
            super().__init__(*args, directory=str(ROOT))

        def do_GET(self):
            if self.path.split("?")[0] != "/src/overlay.js":
                return super().do_GET()
            body = (ROOT / "src" / "overlay.js").read_bytes() + HANDLE
            self.send_response(200)
            self.send_header("Content-Type", "text/javascript")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):
            url = urllib.parse.urlparse(self.path)
            query = dict(urllib.parse.parse_qsl(url.query))
            body = self.rfile.read(int(self.headers["Content-Length"]))
            if url.path in ("/frame", "/chunk"):
                take.pieces[int(query["n"])] = (query.get("key") == "1", body)
            elif url.path == "/config":
                take.config = json.loads(body)
            elif url.path == "/done":
                result = json.loads(body)
                take.error = result.get("error")
                take.scenes = result.get("scenes", [])
                if not take.error and len(take.pieces) != result["pieces"]:
                    take.error = f"{result['pieces']} frames were drawn but {len(take.pieces)} arrived"
                take.finished.set()
            self.send_response(204)
            self.end_headers()

        def end_headers(self):
            self.send_header("Cache-Control", "no-store")
            super().end_headers()

        def log_message(self, *args):
            pass

    return Handler


def shoot(query, page="stage.html", tries=3):
    """Plays the whole film once in a hidden browser and returns what it sent back."""
    for _ in range(tries):
        take = play(query, page)
        if take.error:
            sys.exit(f"The stage failed: {take.error}")
        if take.finished.is_set():
            return take
        print("The browser stopped responding, starting over...")
    sys.exit("The stage did not finish.")


def play(query, page, patience=20):
    """One attempt. Gives up when nothing has arrived for `patience` seconds."""
    browser = next((b for b in BROWSERS if Path(b).exists()), None) or shutil.which("google-chrome") or shutil.which("chromium")
    if not browser:
        sys.exit("Edge or Chrome is needed to record the demo.")
    take = Take()
    server = Server(("127.0.0.1", 0), make_handler(take))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = tempfile.mkdtemp(prefix="cursor-paws-demo-")
    url = f"http://127.0.0.1:{server.server_port}/scripts/demo/{page}?{urllib.parse.urlencode(query)}"
    process = subprocess.Popen(
        [browser, "--headless=new", f"--user-data-dir={profile}", "--no-first-run", "--window-size=1280,900",
         "--disable-background-timer-throttling", "--disable-renderer-backgrounding", url],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        seen = -1
        while not take.finished.wait(patience) and seen < len(take.pieces):
            seen = len(take.pieces)
    finally:
        process.terminate()
        process.wait()
        server.shutdown()
        shutil.rmtree(profile, ignore_errors=True)
    return take


def box(kind, *parts):
    body = b"".join(parts)
    return struct.pack(">I4s", len(body) + 8, kind) + body


def full(kind, *parts, version=0, flags=0):
    return box(kind, struct.pack(">I", version << 24 | flags), *parts)


def write_mp4(path, take, fps):
    """Wraps the browser's H.264 frames in a minimal, fast-starting MP4."""
    width, height = take.config["width"], take.config["height"]
    avcc = bytes(take.config["description"])
    sizes = [len(data) for _, data in take.chunks]
    count, tick = len(sizes), 1000
    scale = fps * tick
    length = count * tick
    matrix = struct.pack(">9I", 0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000)
    keys = [i + 1 for i, (key, _) in enumerate(take.chunks) if key]

    colour = box(b"colr", b"nclx", struct.pack(">3HB", 1, 1, 1, 0x80 if take.config.get("fullRange") else 0))
    avc1 = box(b"avc1", bytes(6), struct.pack(">H", 1), bytes(16), struct.pack(">HH", width, height),
               struct.pack(">IIIH", 0x480000, 0x480000, 0, 1), bytes(32), struct.pack(">Hh", 24, -1),
               box(b"avcC", avcc), colour)

    def moov(offset):
        stbl = box(b"stbl",
                   full(b"stsd", struct.pack(">I", 1), avc1),
                   full(b"stts", struct.pack(">III", 1, count, tick)),
                   full(b"stss", struct.pack(">I", len(keys)), struct.pack(f">{len(keys)}I", *keys)),
                   full(b"stsc", struct.pack(">IIII", 1, 1, count, 1)),
                   full(b"stsz", struct.pack(">II", 0, count), struct.pack(f">{count}I", *sizes)),
                   full(b"stco", struct.pack(">II", 1, offset)))
        minf = box(b"minf", full(b"vmhd", bytes(8), flags=1),
                   box(b"dinf", full(b"dref", struct.pack(">I", 1), full(b"url ", flags=1))), stbl)
        mdia = box(b"mdia", full(b"mdhd", struct.pack(">IIIIHH", 0, 0, scale, length, 0x55C4, 0)),
                   full(b"hdlr", bytes(4), b"vide", bytes(12), b"VideoHandler\0"), minf)
        tkhd = full(b"tkhd", struct.pack(">IIIII", 0, 0, 1, 0, length), bytes(16), matrix,
                    struct.pack(">II", width << 16, height << 16), flags=3)
        mvhd = full(b"mvhd", struct.pack(">IIIIIH", 0, 0, scale, length, 0x10000, 0x100), bytes(10), matrix,
                    bytes(24), struct.pack(">I", 2))
        return box(b"moov", mvhd, box(b"trak", tkhd, mdia))

    ftyp = box(b"ftyp", b"isom", struct.pack(">I", 512), b"isomiso2avc1mp41")
    offset = len(ftyp) + len(moov(0)) + 8
    path.write_bytes(ftyp + moov(offset) + box(b"mdat", *(data for _, data in take.chunks)))


def nearest(colours, palette):
    """Index of the closest palette entry for every colour, without Pillow's rounding."""
    parts = np.array_split(colours.astype(np.float32), len(colours) // 20000 + 1)
    entries = palette.astype(np.float32)
    lengths = (entries ** 2).sum(axis=1)
    return np.concatenate([(lengths - 2 * part @ entries.T).argmin(axis=1) for part in parts])


def pick_palette(colours, counts):
    """White plus the 255 colours that suit the drawings best. Square roots give brief guests a fair share."""
    drawn = colours.min(axis=1) < 253
    colours, weights = colours[drawn], np.sqrt(counts[drawn])
    crowd = np.repeat(colours, np.ceil(weights / 4).astype(int), axis=0)
    start = Image.fromarray(crowd[None]).quantize(255, Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    palette = np.array(start.getpalette()[: 255 * 3], np.float32).reshape(-1, 3)
    for _ in range(10):
        groups = nearest(colours, palette)
        total = np.bincount(groups, weights, len(palette))
        for channel in range(3):
            mean = np.bincount(groups, weights * colours[:, channel], len(palette)) / np.maximum(total, 1e-9)
            palette[:, channel] = np.where(total > 0, mean, palette[:, channel])
    return np.vstack([[255, 255, 255], palette.round()]).astype(np.uint8)


def write_gif(path, frames, fps):
    """One shared palette and no dithering keep the flat background still and the file small."""
    def packed(data):
        pixels = np.asarray(Image.open(io.BytesIO(data)).convert("RGB")).astype(np.uint32)
        return pixels[..., 0] << 16 | pixels[..., 1] << 8 | pixels[..., 2]

    counts = {}
    for data in frames:
        for colour, count in zip(*(a.tolist() for a in np.unique(packed(data), return_counts=True))):
            counts[colour] = counts.get(colour, 0) + count
    keys = np.array(sorted(counts), np.uint32)
    colours = np.stack([keys >> 16, keys >> 8 & 255, keys & 255], axis=1).astype(np.uint8)
    palette = pick_palette(colours, np.array([counts[key] for key in keys.tolist()], np.float64))
    lookup = nearest(colours, palette).astype(np.uint8)

    images = []
    for data in frames:
        image = Image.fromarray(lookup[np.searchsorted(keys, packed(data))])
        image.putpalette(palette.tobytes())
        images.append(image)
    images[0].save(path, save_all=True, append_images=images[1:], duration=round(1000 / fps), loop=0,
                   optimize=True, disposal=1)


def draw_pictures():
    for name, data in zip(("characters", "reactions"), shoot({}, "pictures.html").frames):
        path = ROOT / "assets" / f"showcase-{name}.png"
        Image.open(io.BytesIO(data)).save(path, optimize=True)
        print(f"{path}  {path.stat().st_size / 1e3:.0f} KB")


def main():
    if "--pictures" in sys.argv[1:]:
        return draw_pictures()
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
    out.mkdir(parents=True, exist_ok=True)

    print("Recording the video...")
    write_mp4(out / f"{NAME}.mp4", shoot({"width": 1920, "fps": 60, "mode": "video"}), 60)
    print("Recording the GIF...")
    write_gif(out / f"{NAME}.gif", shoot({"width": 800, "fps": 50, "every": 2, "mode": "frames"}).frames, 25)

    for kind in ("mp4", "gif"):
        path = out / f"{NAME}.{kind}"
        print(f"{path}  {path.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
