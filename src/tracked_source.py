"""Assemble the editor adapter in declaration order, shared by builds and QA."""
from pathlib import Path


def tracked_source(base=Path(__file__).resolve().parent):
    directory = base / "mod" / "tracked"
    names = (directory / "order.txt").read_text("utf8").splitlines()
    files = [directory / (name + ".galaxy") for name in names]
    if not files or len(files) != len(set(files)) or set(files) != set(directory.glob("*.galaxy")):
        raise ValueError("List every tracked Galaxy module exactly once in order.txt")
    return "".join(path.read_text("utf8") for path in files)
