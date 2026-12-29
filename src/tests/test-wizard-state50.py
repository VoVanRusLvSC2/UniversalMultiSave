"""Exercise the same Rust wizard controls used by the desktop host."""
from pathlib import Path
from tempfile import TemporaryDirectory
from concurrent.futures import ThreadPoolExecutor

from ums_scenario.native import core

with TemporaryDirectory() as tmp:
    root = Path(tmp)
    history = core.RecentProjects(root)
    history.update(str(root / "Карта.SC2Map"))
    assert core.RecentProjects(root).items() == history.items()
    history.update()
    assert not core.RecentProjects(root).items()
    assert Path(core.wizard_selection(root / "ComponentList.SC2Components")) == root
    assert core.wizard_slots(" 3, 1 ") == [3, 1]
    assert core.wizard_slots("") is None

with ThreadPoolExecutor(2) as pool:
    for _ in range(100):
        job = core.WizardJob()
        cancel = pool.submit(job.cancel)
        progress = pool.submit(job.progress, "Publishing files")
        if cancel.result():
            assert isinstance(progress.exception(), InterruptedError)
            assert job.cancelled and not job.publishing
        else:
            assert progress.result() is None
            assert job.publishing and not job.cancelled
