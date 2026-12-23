"""Per-build reversal of UMS component changes. No trigger parsing or in-place edits."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path, PureWindowsPath
import re
import shutil
import zipfile


def undo_path(source):
    return source.with_suffix(".ums-undo.zip")


def digest(path):
    if path is None:
        return None
    h = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def component_hashes(first, second):
    """Read both trees independently in bounded batches, preserving key order."""
    keys = sorted(first.keys() | second.keys())
    if len(keys) < 16:
        for key in keys:
            yield key, digest(first.get(key)), digest(second.get(key))
        return
    with ThreadPoolExecutor(max_workers=4, thread_name_prefix="ums-verify") as pool:
        for start in range(0,len(keys),64):
            batch = keys[start:start+64]
            paths = (tree.get(key) for key in batch for tree in (first,second))
            results = iter(pool.map(digest,paths))
            for key in batch:
                yield key, next(results), next(results)


def checked_name(name):
    if not isinstance(name, str) or not name or "\\" in name or ":" in name or "\x00" in name:
        raise ValueError("Invalid component name")
    path = PureWindowsPath(name)
    if (path.anchor or not path.parts or path.as_posix() != name or
            any(p == ".." or p.endswith((" ", ".")) or PureWindowsPath(p).is_reserved()
                for p in path.parts)):
        raise ValueError("Unsafe component path")
    return name.casefold()


def index(folder):
    files = {}
    for file in folder.rglob("*"):
        if file.is_symlink() or getattr(file, "is_junction", lambda: False)():
            raise ValueError("Linked components are not supported")
        if file.is_file():
            key = checked_name(file.relative_to(folder).as_posix())
            if key in files:
                raise ValueError("Duplicate component")
            files[key] = file
    return files


def write_undo(clean, game, destination):
    """Keep the original bytes only for components the generator changed."""
    before, after = index(clean), index(game)
    rows = []
    with zipfile.ZipFile(destination, "x", zipfile.ZIP_DEFLATED) as archive:
        for key, src, dst in component_hashes(before, after):
            old, new = before.get(key), after.get(key)
            if src == dst:
                continue
            name = (old or new).relative_to(clean if old else game).as_posix()
            if old:
                archive.write(old, f"before/{len(rows)}")
            rows.append([name, src, dst])
        if not any(row[0].casefold() == "triggers" and row[2] for row in rows):
            raise ValueError("No generated trigger tree to undo")
        archive.writestr("manifest.json", json.dumps({"schema": 1, "changes": rows}))


def restore_components(folder, backup):
    """Only call with a private temporary copy. Check every conflict before applying."""
    files = index(folder)
    seen, changes, conflicts = set(), [], []
    with zipfile.ZipFile(backup) as archive:
        if archive.getinfo("manifest.json").file_size > 32 * 1024 * 1024:
            raise ValueError("Oversized undo manifest")
        data = json.loads(archive.read("manifest.json"))
        if not isinstance(data, dict) or data.get("schema") != 1 or not isinstance(data.get("changes"), list):
            raise ValueError("Unsupported undo manifest")
        for i, row in enumerate(data["changes"]):
            if not isinstance(row, list) or len(row) != 3:
                raise ValueError("Invalid undo entry")
            name, old, new = row
            key = checked_name(name)
            if key in seen or old == new or any(
                h is not None and (not isinstance(h, str) or not re.fullmatch("[0-9a-f]{64}", h))
                for h in (old, new)
            ):
                raise ValueError("Invalid undo component")
            seen.add(key)
            file = files.get(key)
            if digest(file) != new:
                conflicts.append(name)
            changes.append((file or folder / name, old, f"before/{i}"))
        if "triggers" not in seen or not files.get("triggers"):
            raise ValueError("Missing game trigger tree")
        if conflicts:
            raise ValueError("Different build or modified UMS components — " +
                             ", ".join(conflicts[:4]) + ". Keep your changes in Edit. The map is unchanged.")
        for file, old, entry in changes:
            if old is None:
                file.unlink()
            else:
                file.parent.mkdir(parents=True, exist_ok=True)
                with archive.open(entry) as src, file.open("wb") as out:
                    shutil.copyfileobj(src, out)
                if digest(file) != old:
                    raise ValueError("Damaged original component " + file.name)
