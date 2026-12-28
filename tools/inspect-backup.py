#!/usr/bin/env python3
"""Offline, read-only inspector for the existing C# native100 MySQL backup ZIP."""
import contextlib
import datetime
import hashlib
import json
import os
import re
import stat
import sys
import zipfile
import zlib

MAIN = "mysql/native100.json"
PROFILE = "state/solo-profile.dat"
# Conservative local inspector limits, not a limit on source backup creation.
MAIN_LIMIT = 64 * 1024 * 1024
PROFILE_LIMIT = 1024 * 1024
ARCHIVE_LIMIT = MAIN_LIMIT + PROFILE_LIMIT + 1024 * 1024
CHUNK = 64 * 1024
RATIO_LIMIT = 1000
MAX_I32 = (1 << 31) - 1
MAX_I64 = (1 << 63) - 1
KEY = re.compile(r"[a-z0-9_.-]{1,128}", re.ASCII)
UTC = re.compile(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,7})?(?:Z|\+00:00)", re.ASCII)

class Rejected(Exception):
    """Only a fixed, non-sensitive reason code may cross the CLI boundary."""


def require(condition, reason="invalid-format"):
    if not condition:
        raise Rejected(reason)


def object_pairs(pairs):
    result = {}
    for k, v in pairs:
        require(k not in result)
        result[k] = v
    return result


def parse_constant(_):
    raise Rejected("invalid-format")


def parse_json(value):
    require(isinstance(value, str))
    return json.loads(value, object_pairs_hook=object_pairs, parse_constant=parse_constant)


def integer(value, lower, upper):
    return type(value) is int and lower <= value <= upper


def exact_fields(value, names):
    require(isinstance(value, dict) and set(value) == set(names))


def verify_image(raw):
    image = parse_json(raw.decode("utf-8", errors="strict"))
    exact_fields(image, ("Format", "Schema", "CreatedUtc", "Revision", "Globals",
                         "Accounts", "Characters", "Documents"))
    require(integer(image["Format"], 1, 1) and integer(image["Schema"], 1, 1),
            "unsupported-version")
    require(integer(image["Revision"], 0, MAX_I64 - 1))
    captured = image["CreatedUtc"]
    require(isinstance(captured, str) and UTC.fullmatch(captured))
    # Check calendar validity separately, without emitting the supplied string on failure.
    datetime.datetime.fromisoformat(captured.replace("Z", "+00:00"))
    globals_ = parse_json(image["Globals"])
    require(isinstance(globals_, dict) and "Accounts" not in globals_ and "Characters" not in globals_)
    accounts, characters, documents = (image[k] for k in ("Accounts", "Characters", "Documents"))
    require(all(isinstance(v, list) for v in (accounts, characters, documents)))

    account_ids = set()
    account_ordinals = set()
    for account in accounts:
        exact_fields(account, ("Id", "Ordinal", "Json"))
        aid, ordinal = account["Id"], account["Ordinal"]
        require(isinstance(aid, str) and bool(aid.strip()) and len(aid.encode("utf-16-le")) <= 256)
        require(integer(ordinal, 0, MAX_I32) and ordinal not in account_ordinals and aid not in account_ids)
        nested = parse_json(account["Json"])
        require(isinstance(nested, dict) and nested.get("Id") == aid
                and integer(nested.get("Created"), -MAX_I64 - 1, MAX_I64)
                and (nested.get("PasswordHash") is None or isinstance(nested["PasswordHash"], str)))
        account_ids.add(aid)
        account_ordinals.add(ordinal)

    character_ids = set()
    character_ordinals = set()
    slots = set()
    for character in characters:
        exact_fields(character, ("Id", "AccountId", "Slot", "Name", "Ordinal", "Json"))
        cid, aid, slot, name, ordinal = (character[k] for k in ("Id", "AccountId", "Slot", "Name", "Ordinal"))
        require(integer(cid, 1, 65535) and cid not in character_ids)
        require(isinstance(aid, str) and aid in account_ids and integer(slot, -MAX_I32 - 1, MAX_I32))
        require((aid, slot) not in slots and isinstance(name, str))
        require(integer(ordinal, 0, MAX_I32) and ordinal not in character_ordinals)
        nested = parse_json(character["Json"])
        require(isinstance(nested, dict))
        require(integer(nested.get("Id"), 1, 65535) and nested["Id"] == cid
                and nested.get("AccountId") == aid
                and integer(nested.get("Slot"), -MAX_I32 - 1, MAX_I32) and nested["Slot"] == slot
                and nested.get("Name") == name
                and integer(nested.get("Level"), -MAX_I32 - 1, MAX_I32)
                and integer(nested.get("Job"), -MAX_I32 - 1, MAX_I32))
        parse_json(nested.get("StateJson"))
        character_ids.add(cid)
        character_ordinals.add(ordinal)
        slots.add((aid, slot))
    if character_ids:
        require(integer(globals_.get("NextCharId"), max(character_ids) + 1, MAX_I32))

    doc_keys = set()
    for document in documents:
        exact_fields(document, ("Key", "Revision", "Json"))
        key = document["Key"]
        require(isinstance(key, str) and KEY.fullmatch(key) and key not in doc_keys)
        require(integer(document["Revision"], 1, MAX_I64))
        parse_json(document["Json"])
        doc_keys.add(key)
    return {
        "backend": "mysql", "format": 1, "schema": 1, "capturedUtc": captured,
        "revision": image["Revision"], "accounts": len(accounts),
        "characters": len(characters), "documents": len(documents),
    }


@contextlib.contextmanager
def open_local(path):
    # No implicit search, URL, directory, symlink component or relative traversal.
    require(os.name == "posix" and hasattr(os, "O_NOFOLLOW") and os.open in os.supports_dir_fd,
            "unsupported-platform")
    require(isinstance(path, str) and bool(path) and "://" not in path and "\x00" not in path
            and not path.startswith("//"), "invalid-local-path")
    parts = path.split("/")
    absolute = parts[0] == ""
    if absolute:
        parts.pop(0)
    require(bool(parts) and all(p not in ("", "..") for p in parts)
            and parts[-1] != ".", "invalid-local-path")
    # Resolve every component relative to a directory descriptor using O_NOFOLLOW.
    # The selected file itself is opened once, read-only, and never reopened by path.
    directory_flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open("/" if absolute else ".", directory_flags)
    try:
        for part in parts[:-1]:
            following = os.open(part, directory_flags, dir_fd=fd)
            os.close(fd)
            fd = following
        require(stat.S_ISREG(os.stat(parts[-1], dir_fd=fd, follow_symlinks=False).st_mode),
                "invalid-local-path")
        selected = os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd)
    finally:
        os.close(fd)
    try:
        require(stat.S_ISREG(os.fstat(selected).st_mode), "invalid-local-path")
        with os.fdopen(selected, "rb", closefd=False) as content:
            yield content
    finally:
        os.close(selected)


def check_entry(info, limit):
    require(info.orig_filename == info.filename and not info.is_dir()
            and stat.S_IFMT(info.external_attr >> 16) in (0, stat.S_IFREG)
            and not (info.external_attr & 0x10)
            and info.compress_type in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED)
            and info.flag_bits & ~0x080e == 0, "unsupported-member")
    require(0 <= info.file_size <= limit and 0 <= info.compress_size <= ARCHIVE_LIMIT,
            "size-limit")
    require(info.file_size <= max(1, info.compress_size) * RATIO_LIMIT, "compression-limit")


def read_entry(archive, info, collect):
    # zipfile verifies the ZIP CRC and member metadata while consuming to EOF.
    total = 0
    crc = 0
    data = bytearray() if collect else None
    with archive.open(info, "r") as member:
        while chunk := member.read(CHUNK):
            total += len(chunk)
            crc = zlib.crc32(chunk, crc)
            require(total <= info.file_size, "corrupt-archive")
            if data is not None:
                data.extend(chunk)
    require(total == info.file_size and crc == info.CRC, "corrupt-archive")
    return data


def inspect(path):
    with open_local(path) as content:
        before = os.fstat(content.fileno())
        require(4 <= before.st_size <= ARCHIVE_LIMIT, "size-limit")
        require(content.read(4) == b"PK\x03\x04", "corrupt-archive")
        with zipfile.ZipFile(content, "r") as archive:
            members = archive.infolist()
            require(not archive.comment and len(members) in (1, 2), "unsupported-member")
            by_name = {}
            for member in members:
                require(member.filename in (MAIN, PROFILE) and member.filename not in by_name,
                        "unsupported-member")
                check_entry(member, MAIN_LIMIT if member.filename == MAIN else PROFILE_LIMIT)
                by_name[member.filename] = member
            require(MAIN in by_name and by_name[MAIN].file_size >= 2, "invalid-format")
            profile_present = PROFILE in by_name
            if profile_present:
                read_entry(archive, by_name[PROFILE], collect=False)
            result = verify_image(read_entry(archive, by_name[MAIN], collect=True))
        # An observed archive fingerprint, not an authenticated or stored checksum.
        content.seek(0)
        digest = hashlib.sha256()
        total = 0
        while chunk := content.read(CHUNK):
            total += len(chunk)
            require(total <= before.st_size, "changed-during-read")
            digest.update(chunk)
        after = os.fstat(content.fileno())
        require(total == before.st_size and (before.st_size, before.st_mtime_ns, before.st_ctime_ns)
                == (after.st_size, after.st_mtime_ns, after.st_ctime_ns), "changed-during-read")
        result.update(archiveSha256=digest.hexdigest(), zipCrcChecked=True,
                      soloProfilePresent=profile_present, integrityAuthenticated=False)
        return result


def main(argv):
    if len(argv) != 1:
        print("usage: inspect-backup <explicit-local-zip>", file=sys.stderr)
        return 2
    try:
        result = inspect(argv[0])
    except Rejected as exc:
        print("inspect-backup: " + str(exc), file=sys.stderr)
        return 1
    except Exception:  # Never expose parser details, raw records, paths or secrets.
        print("inspect-backup: unreadable-or-corrupt", file=sys.stderr)
        return 1
    print(json.dumps(result, ensure_ascii=True, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
