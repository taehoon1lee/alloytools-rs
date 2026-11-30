"""Writes a placeholder 32x32 PNG and a PNG-based ICO (stdlib only)."""
import struct
import sys
import zlib
from pathlib import Path


def png(w, h, rgba):
    raw = b"".join(b"\x00" + bytes(rgba) * w for _ in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def ico(png_bytes, w, h):
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", w % 256, h % 256, 0, 0, 1, 32, len(png_bytes), 6 + 16)
    return header + entry + png_bytes


out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
p = png(32, 32, (40, 90, 160, 255))
(out / "icon.png").write_bytes(p)
(out / "icon.ico").write_bytes(ico(p, 32, 32))
print("icons written to", out)
