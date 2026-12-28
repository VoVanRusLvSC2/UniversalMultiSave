"""Path adapters for the Rust component and UMS recovery APIs."""
from pathlib import Path
from .native import map_core


def undo_path(source):
    return source.with_suffix(".ums-undo.zip")


def digest(path):
    return None if path is None else map_core().digest(path)


def component_hashes(first, second):
    yield from map_core().component_hashes(first, second)


def checked_name(name):
    if not isinstance(name, str):
        raise ValueError("Invalid component name")
    return map_core().component_key(name)


def index(folder):
    return {key: Path(path) for key, path in map_core().component_index(folder).items()}


def write_undo(clean, game, destination):
    map_core().write_undo(clean, game, destination)


def restore_components(folder, backup):
    map_core().restore_components(folder, backup)
