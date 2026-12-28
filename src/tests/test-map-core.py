"""Cross-read schema 1 recovery archives and test preflight before writing files."""
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

from ums_scenario.installation import default_id
from ums_scenario.undo import restore_components, write_undo


def stamp(data):
    return sha256(data).hexdigest()


def snapshot(root):
    return {f.relative_to(root).as_posix(): f.read_bytes() for f in root.rglob("*") if f.is_file()}


with TemporaryDirectory() as work:
    root = Path(work)
    original, game = root / "clean", root / "game"
    original.mkdir()
    game.mkdir()
    for folder, version in ((original, b"old"), (game, b"new")):
        (folder / "Triggers").write_bytes(version)
        (folder / "MapScript.galaxy").write_bytes(version + b" script")
    (game / "added").write_bytes(b"added")
    (original / "removed").write_bytes(b"removed")
    built = snapshot(game)
    backup = root / "native.zip"
    write_undo(original, game, backup)
    with ZipFile(backup) as archive:
        manifest = json.loads(archive.read("manifest.json"))
        assert manifest["schema"] == 1
        assert len(manifest["changes"]) == 4
        for i, (name, old, new) in enumerate(manifest["changes"]):
            if old:
                assert stamp(archive.read(f"before/{i}")) == old
            if new:
                assert stamp(built[name]) == new

    def legacy_zip(path, data, damaged=False):
        with ZipFile(path, "w", ZIP_DEFLATED) as out:
            out.writestr("manifest.json", json.dumps(data))
            for i, (name, old, _) in enumerate(data["changes"]):
                if old:
                    payload = (original / name).read_bytes()
                    if damaged and name == "Triggers":
                        payload += b"damage"
                    out.writestr(f"before/{i}", payload)

    legacy = root / "legacy.zip"
    legacy_zip(legacy, manifest, damaged=True)
    try:
        restore_components(game, legacy)
    except ValueError:
        pass
    else:
        raise AssertionError("Corruption accepted")
    assert snapshot(game) == built, "A later corrupt entry changed an earlier component"

    for name in ("../outside", "AUX.txt", "a\\b", "triggers", "a/../b"):
        bad = {"schema": 1, "changes": manifest["changes"] + [[name, None, stamp(b"")]]}
        legacy_zip(legacy, bad)
        try:
            restore_components(game, legacy)
        except ValueError:
            pass
        else:
            raise AssertionError(name)
        assert snapshot(game) == built

    legacy_zip(legacy, manifest)
    restore_components(game, legacy)
    assert snapshot(game) == snapshot(original)

for stem, slug in (("x", "x"), ("foo bar", "foo_bar"), ("_name_", "name"), ("Карта", "Map")):
    expected = stem if stem == slug else slug + "_" + stamp(stem.encode())[:10]
    assert default_id(Path(stem + ".SC2Map")) == expected
print("PASS schema 1 cross-reader, preflight, path aliases and stable map IDs")
