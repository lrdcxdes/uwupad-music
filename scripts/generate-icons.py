import struct
from pathlib import Path
from PIL import Image

SOURCE = Path(r"c:\Users\daniel\PycharmProjects\uwupad\static\favicons\favicon.png")
OUT_DIR = Path(r"c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\icons")
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]

PNG_ICONS = {
    "32x32.png": 32,
    "128x128.png": 128,
    "128x128@2x.png": 256,
    "icon.png": 512,
    "Square30x30Logo.png": 30,
    "Square44x44Logo.png": 44,
    "Square71x71Logo.png": 71,
    "Square89x89Logo.png": 89,
    "Square107x107Logo.png": 107,
    "Square142x142Logo.png": 142,
    "Square150x150Logo.png": 150,
    "Square284x284Logo.png": 284,
    "Square310x310Logo.png": 310,
    "StoreLogo.png": 50,
}

ICNS_CHUNKS = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
]


def save_ico(img: Image.Image, path: Path) -> None:
    import io

    # Build a multi-size ICO with PNG-compressed entries so every exact size is preserved
    entries = []
    blobs = []
    for s in ICO_SIZES:
        resized = img.resize((s, s), Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        resized.save(buf, format="PNG")
        data = buf.getvalue()
        entries.append((s, len(data)))
        blobs.append(data)

    header = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    dir_bytes = bytearray()
    for s, length in entries:
        w = 0 if s == 256 else s
        h = 0 if s == 256 else s
        dir_bytes += struct.pack("<BBBBHHII", w, h, 0, 0, 1, 32, length, offset)
        offset += length

    path.write_bytes(header + bytes(dir_bytes) + b"".join(blobs))


def save_icns(img: Image.Image, path: Path) -> None:
    import io

    chunks = bytearray()
    for ostype, size in ICNS_CHUNKS:
        resized = img.resize((size, size), Image.Resampling.LANCZOS)
        buf = io.BytesIO()
        resized.save(buf, format="PNG")
        data = buf.getvalue()
        chunks += ostype + struct.pack(">I", 8 + len(data)) + data

    header = b"icns" + struct.pack(">I", 8 + len(chunks))
    path.write_bytes(header + bytes(chunks))


def verify_ico(path: Path) -> list[int]:
    raw = path.read_bytes()
    reserved, img_type, count = struct.unpack_from("<HHH", raw, 0)
    assert reserved == 0 and img_type == 1, f"Invalid ICO header in {path}"
    sizes = []
    for i in range(count):
        w, h = struct.unpack_from("<BB", raw, 6 + i * 16)
        sizes.append(256 if w == 0 else w)
    return sizes


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    img = Image.open(SOURCE).convert("RGBA")
    if img.width != img.height:
        side = max(img.width, img.height)
        square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        square.paste(img, ((side - img.width) // 2, (side - img.height) // 2))
        img = square

    for name, size in PNG_ICONS.items():
        resized = img.resize((size, size), Image.Resampling.LANCZOS)
        resized.save(OUT_DIR / name, format="PNG")

    for ico_name in ("favicon.ico", "icon.ico"):
        ico_path = OUT_DIR / ico_name
        save_ico(img, ico_path)
        found = verify_ico(ico_path)
        print(f"{ico_name}: {found} ({ico_path.stat().st_size} bytes)")
        assert found == ICO_SIZES, f"Expected {ICO_SIZES}, got {found}"

    icns_path = OUT_DIR / "icon.icns"
    save_icns(img, icns_path)
    print(f"icon.icns: {icns_path.stat().st_size} bytes")
    print("All icons generated successfully.")


if __name__ == "__main__":
    main()
