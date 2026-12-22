"""Only editor-placed regions with persistent positive IDs are addressable."""
from xml.etree import ElementTree
from ..templates import galaxy


def placed_regions(folder):
    file = folder / "Regions"
    if not file.is_file():
        return ()
    try:
        records = ElementTree.parse(file).findall("region")
        ids = tuple(sorted(int(r.attrib["id"]) for r in records))
    except (ElementTree.ParseError, KeyError, ValueError):
        return ()
    if len(set(ids)) != len(ids) or any(i < 0 or i > 2147483645 for i in ids):
        return ()
    return ids


def region_runtime(ids):
    # Never call RegionFromId with a value taken directly from a bank.
    return (galaxy("WaitRegions")
            .replace("@regionKeys", "\n".join(
                f"    if (area==RegionFromId({i})) {{ return {i+2}; }}" for i in ids))
            .replace("@regionValues", "\n".join(
                f"    if (key=={i+2}) {{ return RegionFromId({i}); }}" for i in ids)))
