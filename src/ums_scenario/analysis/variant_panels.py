"""Pass only the original window facts, before label instrumentation."""
import json

from ..frontend.recovery_ast import _analysis
from ..native import core
from .delayed_labels import families


def retain_variants(source, facts, others):
    keys = ("registrations", "directWidgets", "windowEffects", "shadows", "invalidWrites",
            "unknownRetirement", "opaqueRetirement")
    data = json.dumps({k: facts[k] for k in keys if k in facts})
    body, rows, _, variants = core.retained_panels(_analysis(), source, others, data)
    return body, families(rows), [(owner, fn, flag, tuple(children), profile)
                                  for owner, fn, flag, children, profile in variants]
