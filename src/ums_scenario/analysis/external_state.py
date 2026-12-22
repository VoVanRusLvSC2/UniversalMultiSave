"""Resolve declared SC2Mod dependencies without copying or editing library code."""
import os
from pathlib import Path
import re
import xml.etree.ElementTree as ET

from .globals import declarations
from ..source import clean


def read_source(mod, filename):
    if mod.is_dir():
        path = mod / "Base.SC2Data" / filename
        if not path.resolve().is_relative_to(mod.resolve()) or not path.is_file():
            return ""
        if path.stat().st_size > 16_777_216:
            raise ValueError("Oversized library script")
        return path.read_text("utf-8-sig")
    import mpyq
    with mod.open("rb") as stream:
        archive = mpyq.MPQArchive(stream, listfile=False)
        key = "Base.SC2Data\\" + filename
        entry = archive.get_hash_table_entry(key)
        if not entry:
            return ""
        if archive.block_table[entry.block_table_index].size > 16_777_216:
            raise ValueError("Oversized library script")
        return (archive.read_file(key) or b"").decode("utf-8-sig")


def external_state(folder, code, dependencies, warnings):
    doc = folder / "DocumentInfo"
    if not doc.is_file():
        return []
    roots = [Path(p) for p in dependencies]
    roots += [Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "StarCraft II"]
    mods = []
    for item in ET.parse(doc).findall(".//Dependencies/Value"):
        relative = (item.text or "").replace("\\", "/").split("file:")[-1]
        if not re.fullmatch(r"Mods/[^:]+\.SC2Mod", relative, re.I) or ".." in relative.split("/"):
            continue
        for base in roots:
            path = base / relative
            if path.exists() and path.resolve().is_relative_to(base.resolve()):
                mods.append(path)
                break
    names = set(re.findall(r"\blib\w+_gv_\w+", clean(code)))
    result = []
    known = set()
    for lib in sorted(set(re.findall(r'(?m)^\s*include\s+"(Lib\w+?)(?:_h)?(?:\.galaxy)?"', code))):
        prefix = "lib" + lib[3:] + "_gv_"
        if not any(n.startswith(prefix) for n in names):
            continue
        for mod in reversed(mods):
            try:
                body = read_source(mod, lib + ".galaxy")
                header = read_source(mod, lib + "_h.galaxy")
                if not body and not header:
                    continue
                entries = list(declarations(header + "\n" + body))
            except Exception as exc:
                warnings.append(f"ExternalSkipped\tlibrary\t{lib}\t{type(exc).__name__}")
                continue
            for decl in entries:
                kind, name, _, _ = decl
                if not name.startswith(prefix) or name in known:
                    continue
                if kind == "const":
                    result.append(decl)
                elif kind in ("unit", "unitgroup") or (name in names and kind in ("bool", "fixed", "point", "string")):
                    result.append(decl)
                    warnings.append(f"ExternalBinding\t{kind}\t{name}\t{mod.name}")
                elif name in names:
                    warnings.append(f"ExternalSkipped\t{kind}\t{name}\tUnverified library state")
                known.add(name)
            break
        else:
            warnings.append(f"ExternalSkipped\tlibrary\t{lib}\tSource unavailable")
    return result
