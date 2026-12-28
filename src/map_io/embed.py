"""Host adapter for runtime insertion and installed mod dependencies."""
from hashlib import sha256
import os
from pathlib import Path

from ums_scenario.installation import LIB
from ums_scenario.native import map_core

MOD = Path(__file__).resolve().parents[1] / "UniversalMultiSave.SC2Mod"


def _library(path):
    # Only the distributed library is shared. Author triggers are always read fresh.
    data = Path(path).read_bytes()

    def serialize():
        return map_core().runtime_library(data.decode("utf-8-sig"))

    cache = os.getenv("UMS_AST_CACHE")
    if not cache or cache == "off":
        return serialize()
    from ums_scenario.frontend.tree_cache import cached_result
    from ums_scenario.frontend.query_cache import _engine
    engine = _engine()
    if not engine:
        return serialize()
    key = sha256(engine + LIB.encode() + data).hexdigest()
    return cached_result(Path(cache) / "embedded-library-rust-v1", key, serialize)


def embed(folder):
    map_core().embed_runtime(folder, MOD, _library(MOD / "Triggers"))


def link_local_mods(folder, mods):
    return map_core().link_local_mods(folder, list(mods or ()))
