#!/usr/bin/env python3
"""Generate the 23 GB2312 level-one initial groups; no external inputs."""
from hashlib import sha256
from struct import pack
import sys

STARTS = (
    0xB0A1, 0xB0C5, 0xB2C1, 0xB4EE, 0xB6EA, 0xB7A2,
    0xB8C1, 0xB9FE, 0xBBF7, 0xBFA6, 0xC0AC, 0xC2E8, 0xC4C3,
    0xC5B6, 0xC5BE, 0xC6DA, 0xC8BB, 0xC8F6, 0xCBFA, 0xCDDA,
    0xCEF4, 0xD1B9, 0xD4D1,
)
LETTERS = "ABCDEFGHJKLMNOPQRSTWXYZ"


def generate():
    groups = [[] for _ in LETTERS]
    seen = set()
    group = 0
    for row in range(0xB0, 0xD8):
        for col in range(0xA1, 0xFA if row == 0xD7 else 0xFF):
            code = row << 8 | col
            if group + 1 < len(STARTS) and code == STARTS[group + 1]:
                group += 1
            encoded = bytes((row, col))
            char = encoded.decode("gb2312", "strict")
            if char != encoded.decode("gbk", "strict"):
                raise ValueError("GB2312 and GBK disagree")
            if len(char) != 1 or not 0x4E00 <= ord(char) <= 0x9FFF or char in seen:
                raise ValueError("unexpected or repeated level-one character")
            seen.add(char)
            groups[group].append(char)
    if len(seen) != 3755 or group != 22 or any(not g for g in groups):
        raise ValueError("incomplete level-one mapping")
    data = "".join(letter + ":" + "".join(chars) + "\n"
                   for letter, chars in zip(LETTERS, groups)).encode("utf-8")
    canonical = b"".join(pack("<HB", ord(char), ord(letter))
                         for letter, chars in zip(LETTERS, groups) for char in chars)
    fnv = 0xCBF29CE484222325
    for byte in canonical:
        fnv = ((fnv ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    print(f"entries=3755 groups={len(groups)} SHA256={sha256(canonical).hexdigest()} "
          f"FNV1A64={fnv:016x} file_SHA256={sha256(data).hexdigest()}", file=sys.stderr)
    return data


if __name__ == "__main__":
    sys.stdout.buffer.write(generate())
