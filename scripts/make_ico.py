import math
import struct
import sys
import zlib
from pathlib import Path

MASTER = 768
FRAMES = [16, 32, 48, 64, 256]

BG = (24, 34, 56)
RING = (90, 120, 180)
DISC = (46, 64, 100)
FLAKE = (238, 244, 255)


def build_master():
    size = MASTER
    buf = bytearray(size * size * 4)
    margin = size * 0.04
    radius = size * 0.22
    ring_w = size * 0.012
    cx = cy = size / 2
    disc_r = size * 0.36
    flake_soft = size * 0.008

    segments = []
    for i in range(6):
        ang = math.radians(i * 60)
        dx, dy = math.cos(ang), math.sin(ang)
        segments.append((cx - dx * disc_r, cy - dy * disc_r, cx + dx * disc_r, cy + dy * disc_r))
        for sign in (-1, 1):
            bx = cx + dx * disc_r * 0.62
            by = cy + dy * disc_r * 0.62
            tang = ang + math.radians(sign * 42)
            tx, ty = math.cos(tang), math.sin(tang)
            tip = size * 0.34
            segments.append((bx, by, bx + tx * tip, by + ty * tip))
    half = (size - 2 * margin) / 2
    inner = half - radius

    def seg_distance(px, py, seg):
        x0, y0, x1, y1 = seg
        vx, vy = x1 - x0, y1 - y0
        wx, wy = px - x0, py - y0
        length_sq = vx * vx + vy * vy
        if length_sq == 0.0:
            t = 0.0
        else:
            t = (wx * vx + wy * vy) / length_sq
            t = 0.0 if t < 0.0 else (1.0 if t > 1.0 else t)
        dx = px - (x0 + t * vx)
        dy = py - (y0 + t * vy)
        return math.sqrt(dx * dx + dy * dy)

    for y in range(size):
        py = y + 0.5
        row_base = y * size * 4
        for x in range(size):
            px = x + 0.5
            qx = abs(px - size / 2) - inner
            qy = abs(py - size / 2) - inner
            ax = qx if qx > 0.0 else 0.0
            ay = qy if qy > 0.0 else 0.0
            d_rect = math.sqrt(ax * ax + ay * ay) + min(max(qx, qy), 0.0) - radius
            coverage = 0.5 - d_rect
            if coverage <= 0.0:
                continue
            coverage = 1.0 if coverage > 1.0 else coverage
            ring_key = (d_rect + ring_w) / ring_w
            if ring_key < 0.0:
                ring_key = 0.0
            elif ring_key > 1.0:
                ring_key = 1.0
            r = BG[0] + (RING[0] - BG[0]) * ring_key
            g = BG[1] + (RING[1] - BG[1]) * ring_key
            b = BG[2] + (RING[2] - BG[2]) * ring_key
            dd = math.sqrt((px - cx) * (px - cx) + (py - cy) * (py - cy))
            if dd < disc_r * 1.12:
                disc_key = (disc_r * 1.12 - dd) / (size * 0.02)
                if disc_key < 0.0:
                    disc_key = 0.0
                elif disc_key > 1.0:
                    disc_key = 1.0
                r += (DISC[0] - r) * disc_key
                g += (DISC[1] - g) * disc_key
                b += (DISC[2] - b) * disc_key
            dmin = math.sqrt((px - cx) * (px - cx) + (py - cy) * (py - cy)) - size * 0.055
            for seg in segments:
                dist = seg_distance(px, py, seg)
                if dist < dmin:
                    dmin = dist
            if dmin < size * 0.05:
                flake_key = (size * 0.05 - dmin) / flake_soft
                if flake_key > 1.0:
                    flake_key = 1.0
                r += (FLAKE[0] - r) * flake_key
                g += (FLAKE[1] - g) * flake_key
                b += (FLAKE[2] - b) * flake_key
            idx = row_base + x * 4
            buf[idx] = int(r)
            buf[idx + 1] = int(g)
            buf[idx + 2] = int(b)
            buf[idx + 3] = int(coverage * 255)
    return buf


def resize_box(buf, src, dst):
    out = bytearray(dst * dst * 4)
    step = src / dst
    for y in range(dst):
        y0 = int(y * step)
        y1 = int((y + 1) * step)
        if y1 <= y0:
            y1 = y0 + 1
        for x in range(dst):
            x0 = int(x * step)
            x1 = int((x + 1) * step)
            if x1 <= x0:
                x1 = x0 + 1
            r = g = b = a = 0
            count = 0
            for yy in range(y0, y1):
                base = yy * src * 4
                for xx in range(x0, x1):
                    idx = base + xx * 4
                    r += buf[idx]
                    g += buf[idx + 1]
                    b += buf[idx + 2]
                    a += buf[idx + 3]
                    count += 1
            idx = (y * dst + x) * 4
            out[idx] = r // count
            out[idx + 1] = g // count
            out[idx + 2] = b // count
            out[idx + 3] = a // count
    return out


def png_chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)


def encode_png(rgba, size):
    raw = bytearray()
    for y in range(size):
        raw.append(0)
        raw += rgba[y * size * 4:(y + 1) * size * 4]
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header)
        + png_chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + png_chunk(b"IEND", b"")
    )


def build_ico(frames):
    count = len(frames)
    out = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    entries = bytearray()
    blobs = bytearray()
    for size, data in frames:
        wh = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", wh, wh, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    return bytes(out + entries + blobs)


def main():
    master = build_master()
    frames = []
    for size in FRAMES:
        scaled = master if size == MASTER else resize_box(master, MASTER, size)
        png = encode_png(scaled, size)
        frames.append((size, png))
        print(f"frame {size}px: {len(png)} bytes")
    ico = build_ico(frames)
    root = Path(__file__).resolve().parent.parent
    target = root / "assets" / "icons" / "app-icon.ico"
    target.write_bytes(ico)
    print(f"app-icon.ico: {len(ico)} bytes -> {target}")


if __name__ == "__main__":
    sys.exit(main())
