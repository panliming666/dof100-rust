#!/usr/bin/env python3
"""Project source repair prices/grades in the existing durability catalog order."""
import argparse
import base64
import json
import struct
from pathlib import Path

def project(source: Path, durability: Path) -> bytes:
    rows = json.loads(source.read_text(encoding="utf-8"))
    entries = sorted((int(key), *value) for key, value in rows.items())
    expected = b"NDR1" + struct.pack("<II", 1, len(entries))
    expected += b"".join(struct.pack("<IH", item, maximum) for item, _, _, maximum in entries)
    if expected != durability.read_bytes():
        raise ValueError("source repair IDs or maximum durability differ from pinned catalog")
    payload = bytearray()
    for item, price, grade, maximum in entries:
        if not (0 <= price <= 2**31 - 1 and 0 <= grade <= 255
                and price * (grade + 5) <= 2**31 - 1 and 0 < maximum <= 65535):
            raise ValueError(f"unsupported repair row {item}")
        payload.extend(struct.pack("<IB", price, grade))
    return base64.b64encode(payload) + b"\n"

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("durability", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = project(args.source, args.durability)
    if args.check:
        if args.output.read_bytes() != data:
            raise SystemExit("repair cost catalog differs")
    else:
        args.output.write_bytes(data)

if __name__ == "__main__":
    main()
