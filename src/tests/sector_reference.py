"""Differential test adapter for the retired Python MPQ decoder."""
from ums_scenario.native import core


def read_entry(archive, raw, block):
    """MPQs can mix compressed and full-size raw sectors in the same asset."""
    import bz2
    import struct
    import zlib
    import mpyq

    error = "Cannot read this archive entry. Export SC2Components in the editor."
    if block.flags & mpyq.MPQ_FILE_ENCRYPTED:
        raise ValueError(error)
    if not block.size:
        return b""
    single = bool(block.flags & mpyq.MPQ_FILE_SINGLE_UNIT)
    if single and core is None:
        try:
            return archive.read_file(raw) or b""
        except (RuntimeError, OSError, zlib.error, TypeError) as exc:
            raise ValueError(error) from exc
    archive.file.seek(archive.header["offset"] + block.offset)
    data = archive.file.read(block.archived_size)
    if len(data) != block.archived_size:
        raise ValueError(error)
    if not block.flags & mpyq.MPQ_FILE_COMPRESS:
        return data
    if core is not None:
        shift = None if single else archive.header["sector_size_shift"]
        crc = bool(block.flags & mpyq.MPQ_FILE_SECTOR_CRC)
        try:
            return core.decode_entry(data, block.size, shift, crc)
        except (ValueError, OverflowError) as exc:
            raise ValueError(error) from exc
    sector = 512 << archive.header["sector_size_shift"]
    n = (block.size + sector - 1) // sector
    table = 4 * (n + 1 + bool(block.flags & mpyq.MPQ_FILE_SECTOR_CRC))
    if table > len(data):
        raise ValueError(error)
    offsets = struct.unpack_from(f"<{n+1}I", data)
    if offsets[0] < table or offsets[-1] > len(data):
        raise ValueError(error)
    parts = []
    for i, (start, end) in enumerate(zip(offsets, offsets[1:])):
        expected = min(sector, block.size - i * sector)
        if not 0 < end - start <= expected:
            raise ValueError(error)
        chunk = data[start:end]
        if len(chunk) < expected:
            try:
                if chunk[0] == 2:
                    chunk = zlib.decompress(chunk[1:])
                elif chunk[0] == 16:
                    chunk = bz2.decompress(chunk[1:])
                else:
                    raise ValueError(error)
            except (OSError, EOFError, zlib.error) as exc:
                raise ValueError(error) from exc
        if len(chunk) != expected:
            raise ValueError(error)
        parts.append(chunk)
    return b"".join(parts)
