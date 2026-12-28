from pathlib import PureWindowsPath
import shutil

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


def stage_map(source, folder):
    """Read an editable archive or components directory into a private work folder."""
    if source.is_dir():
        if any(p.is_symlink() or getattr(p,"is_junction",lambda: False)() for p in source.rglob("*")):
            raise ValueError("Choose a map without symbolic links or junctions.")
        shutil.copytree(source, folder)
        return
    if source.suffix.lower() != ".sc2map":
        raise ValueError("Choose an editable .SC2Map or ComponentList.SC2Components.")
    try:
        import mpyq
    except ImportError as exc:
        raise ValueError("Use the bundled app or export SC2Components in the editor.") from exc
    with source.open("rb") as stream:
        archive = mpyq.MPQArchive(stream)
        if not archive.files or len(archive.files) > 50000:
            raise ValueError("Export SC2Components in the editor to keep every file.")
        known = set()
        for raw in archive.files:
            name = raw.decode("utf-8")
            path = PureWindowsPath(name)
            if (not path.parts or path.anchor or ":" in name or ".." in path.parts or
                    any(p.endswith((" ", ".")) or PureWindowsPath(p).is_reserved() for p in path.parts)
                    or path in known):
                raise ValueError("Unsafe or duplicate archive path.")
            known.add(path)
            destination = folder.joinpath(*path.parts)
            if not destination.resolve().is_relative_to(folder.resolve()):
                raise ValueError("Archive entry outside the map.")
            entry = archive.get_hash_table_entry(raw)
            if entry is None:
                raise ValueError("Incomplete file list. Export SC2Components first.")
            block = archive.block_table[entry.block_table_index]
            data = read_entry(archive, raw, block)
            if len(data) != block.size:
                raise ValueError("Incomplete archive entry. Export SC2Components first.")
            destination.parent.mkdir(exist_ok=True, parents=True)
            destination.write_bytes(data)
        # Reject unlisted files instead of publishing a silently truncated map.
        listed = {archive.get_hash_table_entry(f).block_table_index for f in archive.files}
        for special in (b"(listfile)", b"(attributes)", b"(signature)"):
            entry = archive.get_hash_table_entry(special)
            if entry: listed.add(entry.block_table_index)
        if any(i not in listed and b.size for i,b in enumerate(archive.block_table)):
            raise ValueError("Some files are not listed. Export SC2Components first.")


def has_runtime(path):
    """Recognize renamed builds by the embedded UMS layout without extracting the map."""
    if path.is_dir():
        return (path/"Base.SC2Data/UI/Layout/UMS.SC2Layout").is_file()
    if not path.is_file() or path.suffix.casefold() != ".sc2map":
        return False
    import mpyq
    import struct
    try:
        with path.open("rb") as stream:
            archive = mpyq.MPQArchive(stream, listfile=False)
            return archive.get_hash_table_entry(b"Base.SC2Data\\UI\\Layout\\UMS.SC2Layout") is not None
    except (OSError, ValueError, IndexError, KeyError, TypeError, RuntimeError, struct.error):
        # The normal staging path provides detailed read errors.
        return False
