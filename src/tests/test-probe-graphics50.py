"""Reject unrelated graphics log entries when running isolated game probes."""
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from game_probe import graphics_failure

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    current = folder / "test" / "GameTest.SC2Map"
    path = folder / "test Graphics.txt"
    path.write_text("<Parameters> -run Other.SC2Map\nCreateDevice failed:\n", encoding="utf8")
    assert graphics_failure(folder, set(), current) is None
    start = f"<Parameters> -run {current}\nAttempting CreateDevice on adapter [0]\n"
    path.write_text(start+"DirectX call failed\n", encoding="utf8")
    assert graphics_failure(folder, set(), current) is None
    path.write_text(start+"CreateDevice failed:\n", encoding="utf8")
    assert graphics_failure(folder, {path}, current) is None
    assert "adapter [0]" in graphics_failure(folder, set(), current)
print("PASS isolated game probe distinguishes graphics startup errors from script failures")
