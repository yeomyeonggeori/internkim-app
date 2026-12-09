import struct
import unittest
import zlib
from pathlib import Path

RESOURCES = Path(__file__).resolve().parents[2] / "src-tauri" / "gen" / "android" / "app" / "src" / "main" / "res"
DENSITIES = ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"]
# An adaptive icon's foreground is 108 dp; launchers show the middle 72 dp and mask it further.
EDGE_THE_LAUNCHER_CUTS = 12 / 108


def paeth(left, up, up_left):
    estimate = left + up - up_left
    distances = (abs(estimate - left), abs(estimate - up), abs(estimate - up_left))
    return (left, up, up_left)[distances.index(min(distances))]


def rgba_rows(path):
    data = path.read_bytes()
    position, width, height, compressed = 8, 0, 0, b""
    while position < len(data):
        length, kind = struct.unpack(">I4s", data[position : position + 8])
        body = data[position + 8 : position + 8 + length]
        if kind == b"IHDR":
            width, height, depth, color_type = struct.unpack(">IIBB", body[:10])
            if (depth, color_type) != (8, 6):
                raise ValueError(f"{path} is not 8-bit RGBA")
        elif kind == b"IDAT":
            compressed += body
        position += 12 + length
    raw = zlib.decompress(compressed)
    stride, rows, previous = width * 4, [], bytearray(width * 4)
    for row_index in range(height):
        start = row_index * (stride + 1)
        kind, row = raw[start], bytearray(raw[start + 1 : start + 1 + stride])
        for index in range(stride):
            left = row[index - 4] if index >= 4 else 0
            up_left = previous[index - 4] if index >= 4 else 0
            predictor = (0, left, previous[index], (left + previous[index]) // 2, paeth(left, previous[index], up_left))[kind]
            row[index] = (row[index] + predictor) & 0xFF
        rows.append(row)
        previous = row
    return width, rows


class AndroidLauncherIconTests(unittest.TestCase):
    def test_the_foreground_leaves_the_edge_the_launcher_cuts_to_the_background(self):
        for density in DENSITIES:
            path = RESOURCES / f"mipmap-{density}" / "ic_launcher_foreground.png"
            width, rows = rgba_rows(path)
            band = int(width * EDGE_THE_LAUNCHER_CUTS)
            edge_alphas = [
                row[column * 4 + 3]
                for row_index, row in enumerate(rows)
                for column in range(width)
                if min(row_index, column, width - 1 - row_index, width - 1 - column) < band
            ]
            self.assertEqual(max(edge_alphas), 0, f"{path.name} at {density} draws into the edge a launcher masks off")


if __name__ == "__main__":
    unittest.main()
