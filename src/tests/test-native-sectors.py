"""Check the archive adapter independently of the compiler and filesystem."""
from io import BytesIO
from types import SimpleNamespace
from unittest.mock import patch
import bz2
import struct
import zlib

import mpyq
import sector_reference as archive


def decode(data, size, flags=0):
    entry = SimpleNamespace(archived_size=len(data), size=size, offset=0,
                            flags=mpyq.MPQ_FILE_COMPRESS | flags)
    source = SimpleNamespace(file=BytesIO(data), header=dict(offset=0, sector_size_shift=0))
    return archive.read_entry(source, b"example", entry)


def reject(data, size, flags=0):
    try:
        decode(data, size, flags)
    except ValueError:
        return
    raise AssertionError("Invalid archive data accepted")


raw = bytes(range(256)) * 2
tail = b"t" * 511
for algorithm, pack in [(2, zlib.compress), (16, bz2.compress)]:
    chunk = bytes([algorithm]) + pack(tail)
    for flags in [0, mpyq.MPQ_FILE_SECTOR_CRC]:
        header = 16 if flags else 12
        offsets = (header, header + len(raw), header + len(raw) + len(chunk))
        table = struct.pack("<III", *offsets)
        if flags:
            table += struct.pack("<I", offsets[-1] + 8)
        entry = table + raw + chunk + (bytes(8) if flags else b"")
        assert decode(entry, 1023, flags) == raw + tail
        with patch.object(archive, "core", None):
            assert decode(entry, 1023, flags) == raw + tail
        reject(entry, 1022, flags)
        reject(entry[:offsets[-1] - 1], 1023, flags)
        reject(entry, 1023, flags | mpyq.MPQ_FILE_ENCRYPTED)
    if archive.core is not None:
        assert decode(chunk, len(tail), mpyq.MPQ_FILE_SINGLE_UNIT) == tail
        reject(chunk, len(tail) + 1, mpyq.MPQ_FILE_SINGLE_UNIT)
        reject(chunk[:-2], len(tail), mpyq.MPQ_FILE_SINGLE_UNIT)
print("PASS raw, zlib and bzip2 data, CRC tables, single units and damaged sectors")
