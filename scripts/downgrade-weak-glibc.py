#!/usr/bin/env python3
"""Downgrade weak glibc version references above a floor in ELF binaries.

Rust's std links `pidfd_spawnp`/`pidfd_getpid` as WEAK undefined symbols. When
the binary is linked inside the nix shell (glibc 2.42), those references are
stamped `GLIBC_2.39`, so the loader on Ubuntu 22.04 (glibc 2.35) refuses the
binary with `version 'GLIBC_2.39' not found` even though the symbols are weak
and std falls back cleanly when they are absent.

For every WEAK undefined symbol whose version is newer than the floor, this
script makes the reference unversioned (versym index 1) and renames the now
unused version-need entry to GLIBC_2.17 with a corrected ELF hash. On an old
glibc the weak symbol then resolves to 0 (fallback path); on a new glibc it
binds to the symbol's default version. Strong references above the floor are
left untouched and reported as an error — those are a real floor, not a stamp.

Usage: downgrade-weak-glibc.py [--floor 2.35] <binary>...
"""

import struct
import sys

FLOOR = (2, 35)
RENAME_TO = b"GLIBC_2.17"


def sysv_hash(name: bytes) -> int:
    h = 0
    for c in name:
        h = (h << 4) + c
        g = h & 0xF0000000
        if g:
            h ^= g >> 24
        h &= ~g & 0xFFFFFFFF
    return h


def parse_version(name: bytes):
    if not name.startswith(b"GLIBC_"):
        return None
    try:
        parts = tuple(int(p) for p in name[6:].split(b"."))
    except ValueError:
        return None
    return parts


def downgrade(path: str) -> None:
    with open(path, "rb") as fh:
        data = bytearray(fh.read())
    if data[:4] != b"\x7fELF" or data[4] != 2:
        return  # not a 64-bit ELF (e.g. a script in the set); leave it alone

    (e_shoff,) = struct.unpack_from("<Q", data, 0x28)
    e_shentsize, e_shnum, e_shstrndx = struct.unpack_from("<HHH", data, 0x3A)
    secs = []
    for i in range(e_shnum):
        off = e_shoff + i * e_shentsize
        secs.append(struct.unpack_from("<IIQQQQIIQQ", data, off))
    shstr = secs[e_shstrndx]

    def sec_name(sec) -> str:
        start = shstr[4] + sec[0]
        end = data.index(b"\x00", start)
        return data[start:end].decode()

    by_name = {sec_name(s): s for s in secs}
    dynsym, dynstr = by_name[".dynsym"], by_name[".dynstr"]
    versym, verneed = by_name[".gnu.version"], by_name[".gnu.version_r"]

    def str_at(idx: int) -> bytes:
        start = dynstr[4] + idx
        end = data.index(b"\x00", start)
        return bytes(data[start:end])

    # Map version index -> version name from the verneed entries.
    version_names = {}
    verneed_entries = []  # (aux_offset, vna_name, name)
    cur = verneed[4]
    for _ in range(verneed[7]):  # sh_info: number of verneed entries
        _vn_version, vn_cnt, _vn_file, vn_aux, vn_next = struct.unpack_from(
            "<HHIII", data, cur
        )
        aux = cur + vn_aux
        for _ in range(vn_cnt):
            vna_hash, _flags, vna_other, vna_name, vna_next = struct.unpack_from(
                "<IHHII", data, aux
            )
            name = str_at(vna_name)
            version_names[vna_other] = name
            verneed_entries.append((aux, vna_name, name))
            if not vna_next:
                break
            aux += vna_next
        if not vn_next:
            break
        cur += vn_next

    downgraded = []
    strong_above_floor = []
    nsyms = dynsym[5] // dynsym[9]
    for i in range(nsyms):
        off = dynsym[4] + i * dynsym[9]
        (st_name,) = struct.unpack_from("<I", data, off)
        st_info, _shndx = data[off + 4], struct.unpack_from("<H", data, off + 6)[0]
        if _shndx != 0:  # only undefined symbols carry a version need
            continue
        voff = versym[4] + i * 2
        (vidx,) = struct.unpack_from("<H", data, voff)
        vname = version_names.get(vidx & 0x7FFF)
        version = parse_version(vname) if vname else None
        if version is None or version <= FLOOR:
            continue
        bind = st_info >> 4
        name = str_at(st_name)
        if name.startswith(b"__isoc23_"):
            # A C23 header redirect (GCC 15 defaults to gnu23): the classic
            # symbol below has existed since long before the floor, and the
            # C23 delta (0b-prefixed integers, %w) is not something a caller
            # compiled for an older glibc could have been relying on. Point
            # the reference at the classic name, unversioned.
            classic = name[len(b"__isoc23_") :]
            start = dynstr[4] + st_name
            data[start : start + len(classic) + 1] = classic + b"\x00"
            struct.pack_into("<H", data, voff, 1)
            downgraded.append(f"{name.decode()}->{classic.decode()}")
        elif bind == 2:  # STB_WEAK
            struct.pack_into("<H", data, voff, 1)
            downgraded.append(name.decode())
        else:
            strong_above_floor.append((name.decode(), vname.decode()))

    if strong_above_floor:
        raise SystemExit(
            f"{path}: strong references above glibc floor {FLOOR}: {strong_above_floor}"
        )

    if downgraded:
        used = set()
        for i in range(nsyms):
            (vidx,) = struct.unpack_from("<H", data, versym[4] + i * 2)
            used.add(vidx & 0x7FFF)
        for aux, vna_name, name in verneed_entries:
            version = parse_version(name)
            # Rename any version above the floor that no symbol uses anymore.
            idx = next(k for k, v in version_names.items() if v == name)
            if version and version > FLOOR and idx not in used and len(RENAME_TO) == len(name):
                start = dynstr[4] + vna_name
                data[start : start + len(name)] = RENAME_TO
                struct.pack_into("<I", data, aux, sysv_hash(RENAME_TO))
        with open(path, "wb") as fh:
            fh.write(data)
        print(f"{path}: downgraded {sorted(set(downgraded))}")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args[:1] == ["--floor"]:
        FLOOR = tuple(int(p) for p in args[1].split("."))
        args = args[2:]
    if not args:
        raise SystemExit(__doc__)
    for binary in args:
        downgrade(binary)
